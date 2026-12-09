#![forbid(unsafe_code)]

use std::time::Instant;

pub const EMPTY: u64 = 0;
pub const SMALL: u32 = 16;
pub const MARK: u32 = 1 << 31;
pub const RULE_TAG: u32 = 1 << 31;
pub const NIL: u32 = u32::MAX;
pub const SHIFT: usize = 1;

/// Initial letter representation extracted from bzip2 run records (exact match to `cells_lazy::census`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Letter {
    pub byte: u8,
    pub width: u32,
    pub mark: bool,
}

/// Extract initial letters in top (source) order from run records `recs`, total rows `n`, primary index `p`.
/// Identical to `src/cells_lazy.rs::census` + `slots_lazy`.
pub fn letters_from_records(recs: &[u16], n: usize, p: u32) -> Vec<Letter> {
    let mut row = 0u32;
    let mut prev = 256usize;
    let mut start = 0u32;
    let mut at = 0usize;
    let mut at_start = 0u32;
    for (i, &rec) in recs.iter().enumerate() {
        let c = (rec >> 8) as usize;
        let len = (rec & 0xFF) as u32;
        if c != prev {
            start = row;
            prev = c;
        }
        if p.wrapping_sub(row) < len {
            at = i;
            at_start = start;
        }
        row += len;
    }
    assert_eq!(row as usize, n, "record lengths must sum to n");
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

    let mut letters = Vec::with_capacity(recs.len() + 2);
    let mut i = 0;
    while i < recs.len() {
        if i == ia {
            if off > 0 {
                letters.push(Letter {
                    byte: cz as u8,
                    width: off,
                    mark: false,
                });
            }
            letters.push(Letter {
                byte: cz as u8,
                width: 1,
                mark: true,
            });
            if total - off > 1 {
                letters.push(Letter {
                    byte: cz as u8,
                    width: total - off - 1,
                    mark: false,
                });
            }
            i = ib;
            continue;
        }
        let c = (recs[i] >> 8) as u8;
        let mut lam = (recs[i] & 0xFF) as u32;
        i += 1;
        while i < recs.len() && (recs[i] >> 8) as u8 == c {
            lam += (recs[i] & 0xFF) as u32;
            i += 1;
        }
        letters.push(Letter {
            byte: c,
            width: lam,
            mark: false,
        });
    }
    letters
}

/// Extract initial letters directly from an uncompressed BWT last column `ll` and primary index `p`.
pub fn letters_from_column(ll: &[u8], p: u32) -> Vec<Letter> {
    let mut recs = Vec::new();
    for &c in ll {
        if let Some(last) = recs.last_mut() {
            if *last >> 8 == c as u16 && *last & 0xFF < 127 {
                *last += 1;
                continue;
            }
        }
        recs.push((c as u16) << 8 | 1);
    }
    letters_from_records(&recs, ll.len(), p)
}

/// Stable counting-sort bottom order (indices into `letters` sorted stably by `letter.byte`).
pub fn bottom_order_of(letters: &[Letter]) -> Vec<u32> {
    let mut cnt = [0u32; 257];
    for l in letters {
        cnt[l.byte as usize + 1] += 1;
    }
    for c in 0..256 {
        cnt[c + 1] += cnt[c];
    }
    let mut order = vec![0u32; letters.len()];
    for (idx, l) in letters.iter().enumerate() {
        let pos = cnt[l.byte as usize] as usize;
        cnt[l.byte as usize] += 1;
        order[pos] = idx as u32;
    }
    order
}

/// W16 inline arena + binary SLP rule store, matching Cells' descriptor semantics.
pub struct Grammar {
    pub arena: Vec<u8>,
    pub rules: Vec<(u64, u64)>,
    pub inline_births: u64,
    pub rule_births: u64,
    pub tag_compositions: u64,
    pub tag_rule_births: u64,
}

impl Grammar {
    pub fn new(cap_rules: usize) -> Self {
        let mut arena = Vec::with_capacity(256 + cap_rules * 8);
        for b in 0..=255u8 {
            arena.push(b);
        }
        Self {
            arena,
            rules: Vec::with_capacity(cap_rules),
            inline_births: 0,
            rule_births: 0,
            tag_compositions: 0,
            tag_rule_births: 0,
        }
    }

    #[inline(always)]
    pub fn literal(byte: u8, mark: bool) -> u64 {
        let len = 1u32 | if mark { MARK } else { 0 };
        (len as u64) | ((byte as u64) << 32)
    }

    #[inline(always)]
    pub fn is_rule(w: u64) -> bool {
        ((w >> 32) as u32) & RULE_TAG != 0
    }

    #[inline(always)]
    pub fn rule_index(w: u64) -> usize {
        (((w >> 32) as u32) & !RULE_TAG) as usize
    }

    #[inline(always)]
    pub fn arena_offset(w: u64) -> usize {
        (w >> 32) as u32 as usize
    }

    #[inline(always)]
    pub fn word_len(w: u64) -> u32 {
        (w as u32) & !MARK
    }

    /// Concatenate two word descriptors `a` and `b`.
    /// If either is `EMPTY`, returns the other with zero births.
    /// Unmarked results of length <= 16 are inlined in `arena` (W16);
    /// marked words or words > 16 bytes become binary rules.
    #[inline]
    pub fn concat(&mut self, a: u64, b: u64) -> u64 {
        if a == EMPTY {
            return b;
        }
        if b == EMPTY {
            return a;
        }
        let la = a as u32;
        let lb = b as u32;
        debug_assert!((la & MARK) == 0 || (lb & MARK) == 0, "two marked words");
        let len = la.wrapping_add(lb);
        if len <= SMALL {
            let off = self.arena.len();
            let oa = Self::arena_offset(a);
            let ob = Self::arena_offset(b);
            self.arena.extend_from_within(oa..oa + la as usize);
            self.arena.extend_from_within(ob..ob + lb as usize);
            self.inline_births += 1;
            (len as u64) | ((off as u64) << 32)
        } else {
            let idx = self.rules.len() as u32;
            self.rules.push((a, b));
            self.rule_births += 1;
            (len as u64) | (((RULE_TAG | idx) as u64) << 32)
        }
    }

    /// Concatenate two lazy tags (tracked separately for cost attribution).
    #[inline]
    pub fn concat_tag(&mut self, a: u64, b: u64) -> u64 {
        if a == EMPTY {
            return b;
        }
        if b == EMPTY {
            return a;
        }
        self.tag_compositions += 1;
        let before = self.rule_births;
        let res = self.concat(a, b);
        if self.rule_births > before {
            self.tag_rule_births += 1;
        }
        res
    }

    /// Recursive expansion of any word descriptor (for small exhaustive geometry checks only).
    pub fn expand_word(&self, w: u64, out: &mut Vec<u8>) {
        if w == EMPTY {
            return;
        }
        if !Self::is_rule(w) {
            let off = Self::arena_offset(w);
            let len = Self::word_len(w) as usize;
            out.extend_from_slice(&self.arena[off..off + len]);
        } else {
            let (a, b) = self.rules[Self::rule_index(w)];
            self.expand_word(a, out);
            self.expand_word(b, out);
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct WriterStats {
    pub rules_total: u64,
    pub rules_visited: u64,
    pub arena_writes: u64,
    pub deferred_copies: u64,
    pub copy_bytes: u64,
    pub scan_ns: u64,
    pub copy_ns: u64,
    #[allow(dead_code)]
    pub period: usize,
}

/// Sharing-aware one-scan writer (02:12 §3 / `tail >= j` invariant).
/// Works for ANY topologically ordered binary SLP with a single marked literal leaf,
/// including arbitrary DAG sharing, non-adjacent reuse, two reused children per parent,
/// unreachable rules, and short cycles (`p < n`).
pub fn write_sharing_owned(
    g: &mut Grammar,
    root: u64,
    n: usize,
    out: &mut Vec<u8>,
    pos_buf: &mut Vec<u32>,
) -> WriterStats {
    let t0 = Instant::now();
    let p = Grammar::word_len(root) as usize;
    assert!(p > 0 && p <= n, "invalid cycle period p={p}, n={n}");
    out.resize(n, 0);

    if !Grammar::is_rule(root) {
        debug_assert_eq!(p, 1);
        let b = g.arena[Grammar::arena_offset(root)];
        out[..n].fill(b);
        return WriterStats {
            rules_total: g.rules.len() as u64,
            rules_visited: 0,
            arena_writes: 1,
            deferred_copies: 0,
            copy_bytes: (n - 1) as u64,
            scan_ns: t0.elapsed().as_nanos() as u64,
            copy_ns: 0,
            period: p,
        };
    }

    let root_idx = Grammar::rule_index(root);
    let nr = root_idx + 1;
    let rules_total = g.rules.len() as u64;

    // 1. Walk the marked spine to locate the marked byte's offset `j` in the cycle word.
    let mut w = root;
    let mut mark_off = 0usize;
    while Grammar::is_rule(w) {
        let (a, b) = g.rules[Grammar::rule_index(w)];
        if (a as u32) & MARK != 0 {
            w = a;
        } else {
            mark_off += Grammar::word_len(a) as usize;
            w = b;
        }
    }
    let start = (mark_off + SHIFT) % p;

    // 2. Initialize position table (`NIL` = unclaimed).
    pos_buf.clear();
    pos_buf.resize(nr, NIL);
    let pos = pos_buf.as_mut_slice();
    pos[root_idx] = ((p - start) % p) as u32;

    // 3. Single reverse scan: claim first encounter, enqueue subsequent encounters in `rules[tail..nr]`.
    let mut tail = nr;
    let mut rules_visited = 0u64;
    let mut arena_writes = 0u64;
    let p32 = p as u32;
    let rules = g.rules.as_mut_slice();
    let arena = g.arena.as_slice();

    for j in (0..nr).rev() {
        let q = pos[j];
        if q == NIL {
            continue;
        }
        rules_visited += 1;
        let (a, b) = rules[j];
        let la = Grammar::word_len(a);
        let mut right = q + la;
        if right >= p32 {
            right -= p32;
        }
        for (child, d) in [(a, q), (b, right)] {
            if !Grammar::is_rule(child) {
                let off = Grammar::arena_offset(child);
                let len = Grammar::word_len(child) as usize;
                let du = d as usize;
                out[du..du + len].copy_from_slice(&arena[off..off + len]);
                arena_writes += 1;
            } else {
                let ci = Grammar::rule_index(child);
                debug_assert!(ci < j, "rules must be topologically ordered");
                if pos[ci] == NIL {
                    pos[ci] = d;
                } else {
                    // Proved invariant: `tail > j` before decrement, so `tail >= j` after,
                    // never overwriting unread `rules[0..j]`.
                    debug_assert!(tail > j, "command queue overflow: tail={tail}, j={j}");
                    tail -= 1;
                    rules[tail] = (child, d as u64);
                }
            }
        }
    }

    let t1 = Instant::now();
    let deferred_copies = (nr - tail) as u64;
    let mut copy_bytes = 0u64;

    // 4. Execute deferred copy commands in increasing index order (children filled before parents).
    for &(child, d_u64) in &rules[tail..nr] {
        let ci = Grammar::rule_index(child);
        let src = pos[ci] as usize;
        let dst = d_u64 as usize;
        let len = Grammar::word_len(child) as usize;
        debug_assert!(src + len <= p && dst + len <= p);
        out.copy_within(src..src + len, dst);
        copy_bytes += len as u64;
    }

    // 5. Repeat period if short cycle (`p < n`).
    if p < n {
        let mut filled = p;
        while filled < n {
            let chunk = filled.min(n - filled);
            out.copy_within(0..chunk, filled);
            filled += chunk;
        }
    }
    let t2 = Instant::now();

    WriterStats {
        rules_total,
        rules_visited,
        arena_writes,
        deferred_copies,
        copy_bytes,
        scan_ns: (t1 - t0).as_nanos() as u64,
        copy_ns: (t2 - t1).as_nanos() as u64,
        period: p,
    }
}
