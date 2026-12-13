#![forbid(unsafe_code)]

//! W16 arena + binary tag/rule DAG and exact writers (sharing-aware one-scan + two-pass reference).

pub const MARK: u32 = 1 << 31;
pub const SMALL: u32 = 16;
pub const EMPTY_TAG: u64 = 0;
pub const RULE_BIT: u64 = 1 << 31;
const NIL: u32 = u32::MAX;
const SHIFT: usize = 1;

#[derive(Clone, Copy, Debug, Default)]
pub struct WriterStats {
    pub rules_total: u64,
    pub rules_visited: u64,
    pub arena_writes: u64,
    pub copy_commands: u64,
    pub copy_bytes: u64,
    pub short_cycle_blocks: u64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct DagStats {
    pub joins_total: u64,
    pub joins_inline: u64,
    pub joins_rule: u64,
    pub arena_bytes: u64,
}

/// Packed word descriptor:
/// - low 32 bits: byte length (bit 31 = MARK)
/// - high 32 bits: offset in `arena` if bit 31 == 0, else `(rule_idx | RULE_BIT)`
#[inline(always)]
pub fn word_len(w: u64) -> u32 {
    (w as u32) & !MARK
}

#[inline(always)]
pub fn word_is_marked(w: u64) -> bool {
    (w as u32) & MARK != 0
}

#[inline(always)]
pub fn word_is_rule(w: u64) -> bool {
    ((w >> 32) & RULE_BIT) != 0
}

#[inline(always)]
pub fn word_rule_idx(w: u64) -> usize {
    ((w >> 32) & !RULE_BIT) as usize
}

#[inline(always)]
pub fn word_arena_off(w: u64) -> usize {
    (w >> 32) as usize
}

#[inline(always)]
pub fn byte_word(c: u8) -> u64 {
    1u64 | ((c as u64) << 32)
}

#[inline(always)]
pub fn marked_byte_word(c: u8) -> u64 {
    (1u64 | MARK as u64) | ((c as u64) << 32)
}

pub struct WordDag {
    pub arena: Vec<u8>,
    pub arena_len: usize,
    pub rules: Vec<(u64, u64)>,
    // Reusable writer scratch
    pos: Vec<u32>,
    cmds: Vec<(u64, u32)>,
}

impl Default for WordDag {
    fn default() -> Self {
        let mut arena = vec![0u8; 1 << 16];
        for b in 0u16..256 {
            arena[b as usize] = b as u8;
        }
        Self {
            arena,
            arena_len: 256,
            rules: Vec::with_capacity(1 << 14),
            pos: Vec::new(),
            cmds: Vec::new(),
        }
    }
}

impl WordDag {
    pub fn reset(&mut self, est_arena: usize, est_rules: usize) {
        self.arena_len = 256;
        let need = est_arena + 512;
        if self.arena.len() < need {
            self.arena.resize(need, 0);
        }
        self.rules.clear();
        if self.rules.capacity() < est_rules {
            self.rules.reserve(est_rules - self.rules.len());
        }
    }

    #[inline(always)]
    pub fn join<const STATS: bool>(&mut self, a: u64, b: u64, st: &mut DagStats) -> u64 {
        debug_assert!(a != EMPTY_TAG && b != EMPTY_TAG);
        let la = a as u32 as u64;
        let lb = b as u32 as u64;
        let len = la + lb;
        if STATS {
            st.joins_total += 1;
        }
        // MARK is bit 31 of u32, so any marked word has len >= 2^31 > SMALL -> always a rule.
        if len <= SMALL as u64 {
            let off = self.arena_len;
            let oa = word_arena_off(a);
            let ob = word_arena_off(b);
            let la_u = la as usize;
            let lb_u = lb as usize;
            let new_len = off + la_u + lb_u;
            if new_len > self.arena.len() {
                self.arena.resize((new_len * 2).max(1 << 16), 0);
            }
            self.arena.copy_within(oa..oa + la_u, off);
            self.arena.copy_within(ob..ob + lb_u, off + la_u);
            self.arena_len = new_len;
            if STATS {
                st.joins_inline += 1;
                st.arena_bytes += len;
            }
            len | ((off as u64) << 32)
        } else {
            let idx = self.rules.len();
            self.rules.push((a, b));
            if STATS {
                st.joins_rule += 1;
            }
            len | (((idx as u64) | RULE_BIT) << 32)
        }
    }

    #[inline(always)]
    pub fn join_opt<const STATS: bool>(&mut self, a: u64, b: u64, st: &mut DagStats) -> u64 {
        if a == EMPTY_TAG {
            b
        } else if b == EMPTY_TAG {
            a
        } else {
            self.join::<STATS>(a, b, st)
        }
    }

    /// Expand any word to a `Vec<u8>` (for small-column geometry/spelling verification).
    pub fn expand_word(&self, w: u64, out: &mut Vec<u8>) {
        if w == EMPTY_TAG {
            return;
        }
        let mut stack = vec![w];
        while let Some(cur) = stack.pop() {
            if word_is_rule(cur) {
                let (a, b) = self.rules[word_rule_idx(cur)];
                stack.push(b);
                stack.push(a);
            } else {
                let off = word_arena_off(cur);
                let len = word_len(cur) as usize;
                out.extend_from_slice(&self.arena[off..off + len]);
            }
        }
    }

    /// Sharing-aware single-reverse-scan writer (`write_owned_shared`).
    /// Handles arbitrary shared DAGs (non-consecutive multi-parent rule reuse),
    /// root < nr - 1, and short-period blocks (p < n).
    #[inline(never)]
    pub fn write_owned_shared<const STATS: bool>(
        &mut self,
        root: u64,
        n: usize,
        out: &mut Vec<u8>,
        ws: &mut WriterStats,
    ) {
        let p = word_len(root) as usize;
        out.resize(n, 0);
        if p == 0 {
            return;
        }
        if !word_is_rule(root) {
            // Single marked byte (period 1)
            let c = self.arena[word_arena_off(root)];
            out[..n].fill(c);
            if STATS {
                ws.arena_writes += 1;
                if p < n {
                    ws.short_cycle_blocks += 1;
                }
            }
            return;
        }

        let root_idx = word_rule_idx(root);
        let nr = root_idx + 1;
        if STATS {
            ws.rules_total += self.rules.len() as u64;
            if p < n {
                ws.short_cycle_blocks += 1;
            }
        }

        // Find the marked byte's offset `j` inside `root` by walking down the unique marked spine.
        let mut cur = root;
        let mut j_off = 0usize;
        while word_is_rule(cur) {
            let (a, b) = self.rules[word_rule_idx(cur)];
            if word_is_marked(a) {
                cur = a;
            } else {
                j_off += word_len(a) as usize;
                cur = b;
            }
        }
        let start = (j_off + SHIFT) % p;
        let root_pos = ((p - start) % p) as u32;

        // Initialise position table `pos[0..nr]` to NIL.
        self.pos.clear();
        self.pos.resize(nr, NIL);
        self.cmds.clear();

        self.pos[root_idx] = root_pos;

        let p32 = p as u32;
        let arena = &self.arena;
        let rules = &self.rules;
        let pos = &mut self.pos;
        let cmds = &mut self.cmds;

        // Single reverse scan from root_idx down to 0.
        for idx in (0..nr).rev() {
            let q = pos[idx];
            if q == NIL {
                continue;
            }
            if STATS {
                ws.rules_visited += 1;
            }
            let (a, b) = rules[idx];
            let la = word_len(a);
            let mut right = q + la;
            if right >= p32 {
                right -= p32;
            }

            // Process left child `a` at `q`, then right child `b` at `right`.
            // Note: because `start = (j_off + 1) % p`, the marked byte lands at `p - 1`.
            // Therefore no unmarked child ever wraps past `p`! Only rules containing the
            // marked byte wrap, and every marked rule has a unique parent (never copied).
            for (child, dest) in [(a, q), (b, right)] {
                if !word_is_rule(child) {
                    let off = word_arena_off(child);
                    let clen = word_len(child) as usize;
                    let d = dest as usize;
                    out[d..d + clen].copy_from_slice(&arena[off..off + clen]);
                    if STATS {
                        ws.arena_writes += 1;
                    }
                } else {
                    let ci = word_rule_idx(child);
                    if pos[ci] == NIL {
                        // First parent seen in reverse scan owns child `ci`.
                        pos[ci] = dest;
                    } else {
                        // Subsequent parent enqueues deferred copy from `pos[ci]` to `dest`.
                        cmds.push((child, dest));
                        if STATS {
                            ws.copy_commands += 1;
                            ws.copy_bytes += word_len(child) as u64;
                        }
                    }
                }
            }
        }

        // Execute commands in reverse enqueue order (increasing parent index):
        // every command needed to populate `pos[ci]` ran at indices <= ci < parent,
        // so `out[src..src+len]` is completely filled before any copy reads it.
        for &(child, dest) in cmds.iter().rev() {
            let ci = word_rule_idx(child);
            let src = pos[ci] as usize;
            let d = dest as usize;
            let clen = word_len(child) as usize;
            debug_assert!(src + clen <= p && d + clen <= p);
            out.copy_within(src..src + clen, d);
        }

        // Short-period repetition (p < n).
        let mut have = p.min(n);
        while have < n {
            let more = have.min(n - have);
            out.copy_within(0..more, have);
            have += more;
        }
    }

    /// Independent two-pass reference writer (top-down min-position + bottom-up expansion),
    /// matching `write_cells` semantics, used as an independent cross-check against `write_owned_shared`.
    #[inline(never)]
    pub fn write_two_pass(&mut self, root: u64, n: usize, out: &mut Vec<u8>) {
        let p = word_len(root) as usize;
        out.resize(n, 0);
        if p == 0 {
            return;
        }
        if !word_is_rule(root) {
            out[..n].fill(self.arena[word_arena_off(root)]);
            return;
        }
        let root_idx = word_rule_idx(root);
        let nr = root_idx + 1;

        let mut cur = root;
        let mut j_off = 0usize;
        while word_is_rule(cur) {
            let (a, b) = self.rules[word_rule_idx(cur)];
            if word_is_marked(a) {
                cur = a;
            } else {
                j_off += word_len(a) as usize;
                cur = b;
            }
        }
        let start = (j_off + SHIFT) % p;

        self.pos.clear();
        self.pos.resize(nr, NIL);

        // Pass 1a: walk marked spine to seed unmarked spine children and write short ones.
        let mut w = root;
        let mut q = 0usize;
        while word_is_rule(w) {
            let (a, b) = self.rules[word_rule_idx(w)];
            let la = word_len(a) as usize;
            let (plain, at, next) = if word_is_marked(a) {
                (b, q + la, a)
            } else {
                (a, q, b)
            };
            let d = (at + p - start) % p;
            if !word_is_rule(plain) {
                let off = word_arena_off(plain);
                let lx = word_len(plain) as usize;
                out[d..d + lx].copy_from_slice(&self.arena[off..off + lx]);
            } else {
                let ci = word_rule_idx(plain);
                self.pos[ci] = self.pos[ci].min(d as u32);
            }
            if !word_is_marked(a) {
                q += la;
            }
            w = next;
        }
        out[(q + p - start) % p] = self.arena[word_arena_off(w)];

        // Pass 1b: propagate earliest positions descending.
        for idx in (0..nr).rev() {
            let d = self.pos[idx];
            if d == NIL {
                continue;
            }
            let (a, b) = self.rules[idx];
            if word_is_rule(a) {
                let ci = word_rule_idx(a);
                self.pos[ci] = self.pos[ci].min(d);
            }
            if word_is_rule(b) {
                let ci = word_rule_idx(b);
                self.pos[ci] = self.pos[ci].min(d + word_len(a));
            }
        }

        // Pass 2: expand rules ascending.
        for idx in 0..nr {
            let d = self.pos[idx];
            if d == NIL {
                continue;
            }
            let (a, b) = self.rules[idx];
            let la = word_len(a) as usize;
            let lb = word_len(b) as usize;
            let du = d as usize;
            if !word_is_rule(a) {
                let off = word_arena_off(a);
                out[du..du + la].copy_from_slice(&self.arena[off..off + la]);
            } else {
                let f = self.pos[word_rule_idx(a)] as usize;
                if f != du {
                    out.copy_within(f..f + la, du);
                }
            }
            let dr = du + la;
            if !word_is_rule(b) {
                let off = word_arena_off(b);
                out[dr..dr + lb].copy_from_slice(&self.arena[off..off + lb]);
            } else {
                let f = self.pos[word_rule_idx(b)] as usize;
                if f != dr {
                    out.copy_within(f..f + lb, dr);
                }
            }
        }

        // Pass 3: copy any marked-spine long child that lies at a later offset than its first place.
        let mut w = root;
        let mut q = 0usize;
        while word_is_rule(w) {
            let (a, b) = self.rules[word_rule_idx(w)];
            let la = word_len(a) as usize;
            let (plain, at, next) = if word_is_marked(a) {
                (b, q + la, a)
            } else {
                (a, q, b)
            };
            let d = (at + p - start) % p;
            if word_is_rule(plain) {
                let f = self.pos[word_rule_idx(plain)] as usize;
                let lx = word_len(plain) as usize;
                if f != d {
                    out.copy_within(f..f + lx, d);
                }
            }
            if !word_is_marked(a) {
                q += la;
            }
            w = next;
        }

        let mut have = p.min(n);
        while have < n {
            let more = have.min(n - have);
            out.copy_within(0..more, have);
            have += more;
        }
    }
}
