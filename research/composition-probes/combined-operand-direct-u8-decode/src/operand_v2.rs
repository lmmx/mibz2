#![deny(unsafe_op_in_unsafe_fn)]
//! Attempt 2 Rescue: Zero-call, zero-spill SSSE3+BMI2 leaf combined-operand decoder with
//! interleaved 32-byte `Row { next, give }`, fast direct compiler, Kraft escape-mass gate,
//! per-book selector gate, and fast single-u64 escape decoder.

use crate::bits::{Bits, Reg};
use crate::stock_u8::{
    parse_block_header_only, HeaderOrEnd, Huff, Patches, ScanItem, ScannedBlock, SymBuf,
    CHUNK_LEN, CHUNK_STOP, GROUP, MAX_ALPHA, MAX_CODE_LEN, MAX_GROUPS, MAX_SELECTORS,
    PAIR_GATE_SEL, TRIPLE_GATE_SEL,
};
use mibz2::block::MAX_SYMS;
use mibz2::ErrorKind;

#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::*;

/// Minimum block selectors to consider operand tables.
pub const R2_BLOCK_SEL_GATE: usize = 64;
/// Minimum per-book selectors to compile an operand table (rarely-used books use stock Huff).
pub const R2_BOOK_SEL_GATE: usize = 16;
/// Maximum Kraft escape mass (out of `1 << 20 = 1_048_576`, ~2.0%) for operand activation.
pub const MAX_ESCAPE_MASS: u32 = 20_972;

#[derive(Default, Clone, Copy, Debug)]
pub struct FastStats {
    pub books_used: u64,
    pub books_operand: u64,
    pub books_fallback: u64,
    pub escapes: u64,
    pub ceiling_sum: u64,
}

#[repr(C, align(32))]
#[derive(Clone, Copy)]
pub struct Row {
    pub next: [u8; 16],
    pub give: [u8; 16],
}

impl Default for Row {
    fn default() -> Self {
        Self {
            next: [0; 16],
            give: [0; 16],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LeafExit {
    Flush,
    Cut,
    Escape,
    NearEof,
}

#[repr(C, align(64))]
pub struct FastOperandTable<const W: usize, const NROWS: usize> {
    // Hot working set — all accessed from one base pointer (`&self`):
    pub rows: [Row; NROWS],
    pub bank: [u64; 256],
    pub low: [u8; 256],
    pub perm: [u8; 256],
    // Cold metadata (only touched on cut/escape/EOF):
    pub height: [u8; 256],
    pub sym_len: [u8; 256],
    pub limit: [i32; MAX_CODE_LEN],
    pub base: [i32; MAX_CODE_LEN],
    pub full_perm: [u16; MAX_ALPHA],
    pub min_len: u32,
    pub max_len: u32,
    pub alpha: i32,
    pub eob: u16,
    pub ceiling: usize,
    pub n_tokens: usize,
    pub active: bool,
}

impl<const W: usize, const NROWS: usize> Default for FastOperandTable<W, NROWS> {
    fn default() -> Self {
        Self {
            rows: [Row::default(); NROWS],
            bank: [0; 256],
            low: [0; 256],
            perm: [0; 256],
            height: [0; 256],
            sym_len: [0; 256],
            limit: [0; MAX_CODE_LEN],
            base: [0; MAX_CODE_LEN],
            full_perm: [0; MAX_ALPHA],
            min_len: 1,
            max_len: 1,
            alpha: 0,
            eob: 0,
            ceiling: 0,
            n_tokens: 0,
            active: false,
        }
    }
}

pub struct FastOperandScratch<const W: usize, const NROWS: usize> {
    pub runs: Box<[(u8, u16); MAX_SELECTORS]>,
    pub op_tables: Box<[FastOperandTable<W, NROWS>; MAX_GROUPS]>,
    pub stock_tables: Box<[Huff; MAX_GROUPS]>,
    pub chunk: Box<[u8; CHUNK_LEN]>,
    pub patches: Box<Patches>,
}

impl<const W: usize, const NROWS: usize> Default for FastOperandScratch<W, NROWS> {
    fn default() -> Self {
        Self {
            runs: Box::new([(0u8, 0u16); MAX_SELECTORS]),
            op_tables: Box::new(std::array::from_fn(|_| FastOperandTable::default())),
            stock_tables: Box::new(std::array::from_fn(|_| Huff::default())),
            chunk: Box::new([0u8; CHUNK_LEN]),
            patches: Box::default(),
        }
    }
}

impl<const W: usize, const NROWS: usize> FastOperandTable<W, NROWS> {
    /// Fast direct zero-search compilation with `H`-probe heuristic (starting at `min(max_l, 12)`),
    /// compact active-shape counting (no 520-slot zeroing), and Kraft escape-mass gating.
    pub fn build_from_lens(&mut self, lens: &[u8], check_escape_gate: bool) -> bool {
        debug_assert!((W == 7 && NROWS == 256) || (W == 6 && NROWS == 128));
        self.active = false;
        let alpha = lens.len();
        if alpha < 2 || alpha > MAX_ALPHA {
            return false;
        }
        let eob = (alpha - 1) as u16;
        let n_copy = alpha.min(256);
        self.sym_len[..n_copy].copy_from_slice(&lens[..n_copy]);

        let mut counts = [0i32; MAX_CODE_LEN];
        let mut min_l = 23usize;
        let mut max_l = 0usize;
        for &l in lens {
            let lu = l as usize;
            if !(1..=20).contains(&lu) {
                return false;
            }
            counts[lu] += 1;
            if lu < min_l {
                min_l = lu;
            }
            if lu > max_l {
                max_l = lu;
            }
        }

        // Verify Kraft completeness.
        let mut open = 1i32;
        for d in 1..=max_l {
            open = open * 2 - counts[d];
            if open < 0 {
                return false;
            }
        }
        if open != 0 {
            return false;
        }

        // Early O(1) reject for near-uniform / high-entropy books (`min_l >= 7` means no
        // multi-symbol packing and high escape rate at <=16 columns; routes `records`/`random`
        // straight to stock `Huff` in <50 ns with zero wasted tree build!).
        if check_escape_gate && min_l >= 7 {
            return false;
        }

        // Compute Kraft escape mass above each ceiling `h` (in units of 2^-20).
        let mut esc_mass_above = [0u32; MAX_CODE_LEN];
        let mut acc_mass = 0u32;
        for d in (1..=max_l).rev() {
            esc_mass_above[d] = acc_mass;
            acc_mass += (counts[d] as u32) << (20 - d);
        }
        esc_mass_above[0] = acc_mass;

        let mut h_min = min_l;
        if check_escape_gate {
            while h_min < max_l && esc_mass_above[h_min] > MAX_ESCAPE_MASS {
                h_min += 1;
            }
            if esc_mass_above[h_min] > MAX_ESCAPE_MASS {
                return false;
            }
        }

        // Canonical base/limit/full_perm.
        let mut base = [0i32; MAX_CODE_LEN];
        let mut pos = [0u16; MAX_CODE_LEN];
        let mut acc = 0i32;
        for i in 1..MAX_CODE_LEN {
            base[i] = acc;
            pos[i] = acc as u16;
            acc += counts[i];
        }
        for (j, &l) in lens.iter().enumerate() {
            let lu = l as usize;
            let idx = pos[lu] as usize;
            self.full_perm[idx] = j as u16;
            pos[lu] = (idx + 1) as u16;
        }
        let mut limit = [0i32; MAX_CODE_LEN];
        let mut vec = 0i32;
        for i in min_l..=max_l {
            vec += counts[i];
            limit[i] = vec - 1;
            vec <<= 1;
        }
        for i in min_l + 1..=max_l {
            base[i] = ((limit[i - 1] + 1) << 1) - base[i];
        }
        self.limit = limit;
        self.base = base;
        self.min_len = min_l as u32;
        self.max_len = max_l as u32;
        self.alpha = alpha as i32;
        self.eob = eob;

        // Build full canonical tree ONCE on stack (<= 257 internal nodes).
        let mut full_child = [[-1i16; 2]; 258];
        let mut node_depth = [0u8; 258];
        let mut node_bit = [-1i8; 258];
        let mut n_nodes = 1usize;
        let mut level_start = 0usize;
        let mut level_end = 1usize;
        let mut perm_cursor = 0usize;
        let mut nodes_at_depth_end = [0usize; MAX_CODE_LEN];
        nodes_at_depth_end[0] = 1;

        for d in 1..=max_l {
            let c_d = counts[d] as usize;
            let next_start = n_nodes;
            let mut leaves_left = c_d;
            for parent in level_start..level_end {
                for b in 0..2 {
                    if leaves_left > 0 {
                        let sym = self.full_perm[perm_cursor];
                        if sym == eob || sym == 256 {
                            full_child[parent][b] = -1;
                        } else {
                            full_child[parent][b] = -2 - (perm_cursor as i16);
                        }
                        perm_cursor += 1;
                        leaves_left -= 1;
                    } else {
                        let idx = n_nodes;
                        node_depth[idx] = d as u8;
                        node_bit[idx] = b as i8;
                        full_child[parent][b] = idx as i16;
                        n_nodes += 1;
                    }
                }
            }
            level_start = next_start;
            level_end = n_nodes;
            nodes_at_depth_end[d] = n_nodes;
        }

        // Ordinary leaf mapping.
        let mut live_ord_of_perm = [-1i16; 258];
        let mut live_len_at_depth = [0usize; MAX_CODE_LEN];
        let mut n_ord_at_depth = [0usize; MAX_CODE_LEN];
        let mut cur_live = 0usize;
        let mut p_idx = 0usize;
        for d in 1..=max_l {
            let c_d = counts[d] as usize;
            for _ in 0..c_d {
                let sym = self.full_perm[p_idx];
                if sym != eob && sym != 256 {
                    live_ord_of_perm[p_idx] = cur_live as i16;
                    self.perm[cur_live] = sym as u8;
                    cur_live += 1;
                    n_ord_at_depth[d] += 1;
                }
                p_idx += 1;
            }
            live_len_at_depth[d] = cur_live;
        }

        // Helper closure to evaluate a candidate ceiling `h` in O(active_n) with compact shape
        // counting (singletons counted in O(1), NO 520-slot zeroing!).
        let mut eff_child = [[-1i16; 2]; 258];
        let mut sub_height = [0u8; 258];
        let mut sub_lo = [0u16; 258];
        let mut sub_shape = [0u16; 258];
        let mut sub_by = [[0u16; 8]; 258];
        let mut shape_keys = [0u32; 258];

        let try_h = |h: usize,
                     eff_child: &mut [[i16; 2]; 258],
                     sub_height: &mut [u8; 258],
                     sub_lo: &mut [u16; 258],
                     sub_shape: &mut [u16; 258],
                     sub_by: &mut [[u16; 8]; 258],
                     shape_keys: &mut [u32; 258]|
         -> Option<(usize, usize, [usize; 8], usize)> {
            if live_len_at_depth[h] == 0 {
                return None;
            }
            let active_n = nodes_at_depth_end[h - 1];
            if active_n == 0 {
                return None;
            }

            let mut n_shapes = 0usize;
            let mut first = [0usize; 8];

            for i in (0..active_n).rev() {
                let mut marks = [-1i16; 2];
                let mut lo = 300u16;
                let mut ht = 0u8;
                let mut by = [0u16; 8];

                for b in 0..2 {
                    let raw_c = full_child[i][b];
                    if raw_c == -1 {
                        eff_child[i][b] = -1;
                        marks[b] = -1;
                    } else if raw_c < -1 {
                        let lord = live_ord_of_perm[(-2 - raw_c) as usize];
                        eff_child[i][b] = -2 - lord;
                        lo = lo.min(lord as u16);
                        ht = ht.max(1);
                        for d in 1..=W {
                            by[d] += 1;
                        }
                        marks[b] = 0;
                    } else {
                        let cu = raw_c as usize;
                        if cu >= active_n || sub_height[cu] == 0 {
                            eff_child[i][b] = -1;
                            marks[b] = -1;
                        } else {
                            eff_child[i][b] = raw_c;
                            lo = lo.min(sub_lo[cu]);
                            ht = ht.max(sub_height[cu].saturating_add(1));
                            for d in 1..=W {
                                by[d] += sub_by[cu][d - 1];
                            }
                            marks[b] = sub_shape[cu] as i16;
                        }
                    }
                }

                sub_height[i] = ht;
                sub_lo[i] = lo;
                sub_by[i] = by;
                if ht == 0 {
                    sub_shape[i] = 0;
                    continue;
                }

                let key = ((marks[0] as u16 as u32) << 16) | (marks[1] as u16 as u32);
                let mut sid = n_shapes;
                for s in 0..n_shapes {
                    if shape_keys[s] == key {
                        sid = s;
                        break;
                    }
                }
                if sid == n_shapes {
                    shape_keys[n_shapes] = key;
                    n_shapes += 1;
                }
                sub_shape[i] = (sid + 1) as u16;
                for w in 1..=W {
                    if (by[w] as usize) > first[w] {
                        first[w] = by[w] as usize;
                    }
                }
            }

            if sub_height[0] == 0 {
                return None;
            }

            // Single-bank token count.
            let mut tails = [0usize; 8];
            for w in 0..=W {
                let mut t = 1usize;
                for a in 1..=w {
                    let cnt_a = if a <= h { n_ord_at_depth[a] } else { 0 };
                    t += cnt_a * tails[w - a];
                }
                tails[w] = t;
            }
            let mut size = 1usize;
            for d in 1..=W {
                size += (first[d] - first[d - 1]) * tails[W - d];
            }
            if size > 256 {
                return None;
            }

            // Fast compact column count (singletons tallied directly, only 1..=n_shapes in cnt0/cnt1).
            let mut cnt0 = [0u16; 260];
            let mut cnt1 = [0u16; 260];
            let mut c0 = 0usize;
            let mut c1 = 0usize;
            for i in 0..active_n {
                let ht = sub_height[i] as usize;
                if ht == 0 {
                    continue;
                }
                let nb = node_bit[i];
                if ht > W {
                    if nb <= 0 {
                        c0 += 1;
                    }
                    if nb != 0 {
                        c1 += 1;
                    }
                } else {
                    let s = sub_shape[i] as usize;
                    if nb <= 0 {
                        cnt0[s] += 1;
                    }
                    if nb != 0 {
                        cnt1[s] += 1;
                    }
                }
            }
            for s in 1..=n_shapes {
                if cnt0[s] > 0 {
                    c0 += (cnt0[s] as usize + 7) >> 3;
                }
                if cnt1[s] > 0 {
                    c1 += (cnt1[s] as usize + 7) >> 3;
                }
            }
            if c0.max(c1) <= 16 {
                Some((active_n, n_shapes, first, size))
            } else {
                None
            }
        };

        // Smart H-probe: start at `h0 = max_l.min(12).max(h_min)`.
        // If `h0` fits and its Kraft escape mass is already <= 0.5% (5,243 / 2^20), accept
        // immediately in ONE single `try_h` pass (no wasted upward probe + restore pass!).
        let h0 = max_l.min(12).max(h_min);
        let mut chosen_h = 0usize;
        let mut chosen_active_n = 0usize;
        let mut chosen_n_shapes = 0usize;
        let mut chosen_first = [0usize; 8];
        let mut chosen_tokens = 0usize;

        if let Some((an, ns, f, sz)) = try_h(
            h0,
            &mut eff_child,
            &mut sub_height,
            &mut sub_lo,
            &mut sub_shape,
            &mut sub_by,
            &mut shape_keys,
        ) {
            chosen_h = h0;
            chosen_active_n = an;
            chosen_n_shapes = ns;
            chosen_first = f;
            chosen_tokens = sz;
            if esc_mass_above[h0] > 5_243 {
                let mut h_try = h0 + 1;
                let mut failed_up = false;
                while h_try <= max_l {
                    if let Some((an2, ns2, f2, sz2)) = try_h(
                        h_try,
                        &mut eff_child,
                        &mut sub_height,
                        &mut sub_lo,
                        &mut sub_shape,
                        &mut sub_by,
                        &mut shape_keys,
                    ) {
                        chosen_h = h_try;
                        chosen_active_n = an2;
                        chosen_n_shapes = ns2;
                        chosen_first = f2;
                        chosen_tokens = sz2;
                        h_try += 1;
                    } else {
                        failed_up = true;
                        break;
                    }
                }
                if failed_up {
                    let _ = try_h(
                        chosen_h,
                        &mut eff_child,
                        &mut sub_height,
                        &mut sub_lo,
                        &mut sub_shape,
                        &mut sub_by,
                        &mut shape_keys,
                    );
                }
            }
        } else {
            let mut h_try = h0;
            while h_try > h_min {
                h_try -= 1;
                if let Some((an, ns, f, sz)) = try_h(
                    h_try,
                    &mut eff_child,
                    &mut sub_height,
                    &mut sub_lo,
                    &mut sub_shape,
                    &mut sub_by,
                    &mut shape_keys,
                ) {
                    chosen_h = h_try;
                    chosen_active_n = an;
                    chosen_n_shapes = ns;
                    chosen_first = f;
                    chosen_tokens = sz;
                    break;
                }
            }
        }

        if chosen_h == 0 {
            return false;
        }

        // Assign states `state_of[a][u]` and column representatives `rep[a][col]`.
        let active_n = chosen_active_n;
        let n_shapes = chosen_n_shapes;
        let mut state_of = [[0u8; 258]; 2];
        let mut rep = [[0usize; 16]; 2];
        let mut nclass = [0usize; 2];

        // Compact linked lists for `1..=n_shapes` only; singletons (`ht > W`) assigned directly!
        let root_is_tall = (sub_height[0] as usize) > W;
        let root_shape = sub_shape[0] as usize;

        for a in 0..2 {
            let mut head = [-1i16; 260];
            let mut tail_ll = [-1i16; 260];
            let mut next_ll = [-1i16; 258];
            let mut tall_list = [0u16; 16];
            let mut n_tall = 0usize;

            for i in 0..active_n {
                let ht = sub_height[i] as usize;
                if ht == 0 {
                    continue;
                }
                if node_bit[i] >= 0 && node_bit[i] != a as i8 {
                    continue;
                }
                if ht > W {
                    tall_list[n_tall] = i as u16;
                    n_tall += 1;
                } else {
                    let s = sub_shape[i] as usize;
                    if head[s] < 0 {
                        head[s] = i as i16;
                        tail_ll[s] = i as i16;
                    } else {
                        next_ll[tail_ll[s] as usize] = i as i16;
                        tail_ll[s] = i as i16;
                    }
                }
            }

            // Root ALWAYS gets state 0 (col 0, slot 0)!
            if root_is_tall {
                for &u16_idx in &tall_list[..n_tall] {
                    let u = u16_idx as usize;
                    let col = nclass[a];
                    rep[a][col] = u;
                    nclass[a] += 1;
                    let s = col as u8;
                    state_of[a][u] = s;
                    let s_idx = (s as usize) + (a << 7);
                    self.low[s_idx] = sub_lo[u] as u8;
                    self.height[s_idx] = node_depth[u];
                }
                for sh in 1..=n_shapes {
                    let mut cur = head[sh];
                    let mut j = 0usize;
                    while cur >= 0 {
                        let u = cur as usize;
                        if j & 7 == 0 {
                            rep[a][nclass[a]] = u;
                            nclass[a] += 1;
                        }
                        let col = nclass[a] - 1;
                        let s = (col as u8) | (((j & 7) as u8) << 4);
                        state_of[a][u] = s;
                        let s_idx = (s as usize) + (a << 7);
                        self.low[s_idx] = sub_lo[u] as u8;
                        self.height[s_idx] = node_depth[u];
                        j += 1;
                        cur = next_ll[u];
                    }
                }
            } else {
                // Emit root's shape first, then remaining shapes, then singletons.
                for pass in 0..2 {
                    let r_start = if pass == 0 { root_shape } else { 1 };
                    let r_end = if pass == 0 { root_shape + 1 } else { n_shapes + 1 };
                    for sh in r_start..r_end {
                        if pass == 1 && sh == root_shape {
                            continue;
                        }
                        let mut cur = head[sh];
                        let mut j = 0usize;
                        while cur >= 0 {
                            let u = cur as usize;
                            if j & 7 == 0 {
                                rep[a][nclass[a]] = u;
                                nclass[a] += 1;
                            }
                            let col = nclass[a] - 1;
                            let s = (col as u8) | (((j & 7) as u8) << 4);
                            state_of[a][u] = s;
                            let s_idx = (s as usize) + (a << 7);
                            self.low[s_idx] = sub_lo[u] as u8;
                            self.height[s_idx] = node_depth[u];
                            j += 1;
                            cur = next_ll[u];
                        }
                    }
                }
                for &u16_idx in &tall_list[..n_tall] {
                    let u = u16_idx as usize;
                    let col = nclass[a];
                    rep[a][col] = u;
                    nclass[a] += 1;
                    let s = col as u8;
                    state_of[a][u] = s;
                    let s_idx = (s as usize) + (a << 7);
                    self.low[s_idx] = sub_lo[u] as u8;
                    self.height[s_idx] = node_depth[u];
                }
            }
            debug_assert!(nclass[a] <= 16);
            debug_assert_eq!(state_of[a][0], 0);
        }

        // Step 2: 1-bit transition DP for `tail[1..(1 << W)]`.
        let win_len = 1usize << W;
        let mut tail_node = [-1i16; 128];
        let mut tail_exit = [0u8; 128];
        let mut tail_later = [1u8; 128];
        let mut tail_syms = [0u64; 128];
        let mut tail_cnt = [0u8; 128];
        let mut tail_complete = [false; 128];

        tail_node[1] = 0;
        tail_exit[1] = 0;
        tail_later[1] = 1;
        tail_syms[1] = 0;
        tail_cnt[1] = 0;
        tail_complete[1] = true;

        for mk in 2..win_len {
            let par = mk >> 1;
            let b = mk & 1;
            let pn = tail_node[par];
            if pn < 0 {
                tail_node[mk] = -1;
                tail_exit[mk] = 0x80;
                tail_later[mk] = tail_later[par];
                tail_syms[mk] = tail_syms[par];
                tail_cnt[mk] = tail_cnt[par];
                tail_complete[mk] = false;
            } else {
                let c = eff_child[pn as usize][b];
                if c == -1 {
                    tail_node[mk] = -1;
                    tail_exit[mk] = 0x80;
                    tail_later[mk] = tail_later[par];
                    tail_syms[mk] = tail_syms[par];
                    tail_cnt[mk] = tail_cnt[par];
                    tail_complete[mk] = false;
                } else if c < -1 {
                    let lord = (-2 - c) as usize;
                    let sym = self.perm[lord] as u64;
                    let cnt = tail_cnt[par] + 1;
                    tail_node[mk] = 0;
                    tail_exit[mk] = 0;
                    tail_later[mk] = mk as u8;
                    tail_syms[mk] = tail_syms[par] | (sym << (8 * cnt as u32));
                    tail_cnt[mk] = cnt;
                    tail_complete[mk] = true;
                } else {
                    tail_node[mk] = c;
                    tail_exit[mk] = state_of[b][c as usize];
                    tail_later[mk] = tail_later[par];
                    tail_syms[mk] = tail_syms[par];
                    tail_cnt[mk] = tail_cnt[par];
                    tail_complete[mk] = false;
                }
            }
        }

        // Step 3: Populate single spelling bank + direct `tail_start[mk]` lookup.
        let mut start = [0u8; 128];
        self.bank[0] = 0;
        let mut next_tok = 1usize;
        for mk in 1..win_len {
            if tail_complete[mk] {
                let w = (31 - (mk as u32).leading_zeros()) as usize;
                let max_rel = chosen_first[W - w];
                start[mk] = next_tok as u8;
                let n_syms = (tail_cnt[mk] as u64) + 1;
                let base_val = tail_syms[mk] | (n_syms << 56);
                for j in 0..max_rel {
                    self.bank[next_tok + j] = base_val | (j as u64);
                }
                next_tok += max_rel;
            }
        }
        debug_assert_eq!(next_tok, chosen_tokens);

        let mut tail_start = [0u8; 128];
        for mk in 1..win_len {
            tail_start[mk] = start[tail_later[mk] as usize];
        }

        // Step 4: Fill interleaved `rows[row].next[col]` and `rows[row].give[col]` via prefix DFS.
        let mut stack = [(0usize, 0usize, 0usize); 16];
        for a in 0..2 {
            let row_base = a << W;
            for col in 0..nclass[a] {
                let p = rep[a][col];
                let p_lo = sub_lo[p] as usize;
                let mut sp = 0usize;
                stack[sp] = (p, 0, 0);
                sp += 1;
                while sp > 0 {
                    sp -= 1;
                    let (node, f, kp) = stack[sp];
                    if f == W {
                        let row = row_base | kp;
                        self.rows[row].next[col] = state_of[kp & 1][node];
                        self.rows[row].give[col] = 0;
                    } else {
                        let nf = f + 1;
                        let rem_bits = W - nf;
                        let span = 1usize << rem_bits;
                        let t_base = 1usize << rem_bits;
                        for b in 0..2 {
                            let c = eff_child[node][b];
                            let nkp = (kp << 1) | b;
                            if c == -1 {
                                let base_row = row_base | (nkp << rem_bits);
                                for rem in 0..span {
                                    let r = &mut self.rows[base_row | rem];
                                    r.next[col] = 0x80;
                                    r.give[col] = 0;
                                }
                            } else if c < -1 {
                                let lord = (-2 - c) as usize;
                                let rel = (lord - p_lo) as u8;
                                let base_row = row_base | (nkp << rem_bits);
                                for rem in 0..span {
                                    let mk = t_base | rem;
                                    let r = &mut self.rows[base_row | rem];
                                    r.next[col] = tail_exit[mk];
                                    r.give[col] = tail_start[mk] + rel;
                                }
                            } else {
                                stack[sp] = (c as usize, nf, nkp);
                                sp += 1;
                            }
                        }
                    }
                }
            }
        }

        self.ceiling = chosen_h;
        self.n_tokens = chosen_tokens;
        self.active = true;
        true
    }

    /// Fast single-u64 escape decoder (~12 insns on in-bounds fast path, exact Bits fallback near EOF).
    #[cold]
    #[inline(never)]
    pub fn decode_escape(&self, data: &[u8], at: usize) -> Result<(u16, usize), ErrorKind> {
        let byte = at >> 3;
        if byte + 8 <= data.len() {
            // SAFETY: `byte + 8 <= data.len()`.
            let raw = unsafe {
                u64::from_be((data.as_ptr().add(byte) as *const u64).read_unaligned())
            };
            let bits = raw << (at & 7);
            let mut zn = self.min_len;
            loop {
                let zvec = (bits >> (64 - zn)) as i32;
                if zvec <= self.limit[zn as usize] {
                    let i = zvec - self.base[zn as usize];
                    return if (0..self.alpha).contains(&i) {
                        Ok((self.full_perm[i as usize], zn as usize))
                    } else {
                        Err(ErrorKind::BadHuffmanCode)
                    };
                }
                zn += 1;
                if zn > 20 {
                    return Err(ErrorKind::BadHuffmanCode);
                }
            }
        }
        let mut br = Bits::at(data, at as u64);
        let mut zn = self.min_len;
        let mut zvec = br.peek(zn) as i32;
        while zvec > self.limit[zn as usize] {
            zn += 1;
            if zn > 20 {
                return Err(ErrorKind::BadHuffmanCode);
            }
            zvec = br.peek(zn) as i32;
        }
        let i = zvec - self.base[zn as usize];
        if (0..self.alpha).contains(&i) {
            Ok((self.full_perm[i as usize], zn as usize))
        } else {
            Err(ErrorKind::BadHuffmanCode)
        }
    }

    /// Zero-call, zero-spill, zero-`vzeroupper` SSSE3+BMI2 hot 8-tile leaf!
    ///
    /// # Safety
    /// Requires SSSE3 + BMI2 (checked before calling); `chunk_ptr` must have `CHUNK_LEN` bytes
    /// with `ck <= CHUNK_STOP + 64`; `safe_end_byte <= data.len().saturating_sub(16)`.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx,bmi2")]
    #[inline(never)]
    unsafe fn decode_groups_leaf(
        &self,
        data_ptr: *const u8,
        mut byte_idx: usize,
        safe_end_byte: usize,
        off: u32,
        chunk_ptr: *mut u8,
        mut ck: usize,
        mut left: usize,
        mut cur_s: u8,
    ) -> (LeafExit, usize, usize, usize, u8) {
        let mut state_xmm = _mm_cvtsi32_si128(cur_s as i32);
        let rows_ptr = self.rows.as_ptr();
        let bank_ptr = self.bank.as_ptr();
        let low_ptr = self.low.as_ptr();
        let perm_ptr = self.perm.as_ptr();

        loop {
            if byte_idx >= safe_end_byte {
                return (LeafExit::NearEof, byte_idx, ck, left, cur_s);
            }
            if ck > CHUNK_STOP {
                return (LeafExit::Flush, byte_idx, ck, left, cur_s);
            }

            // SAFETY: `byte_idx < safe_end_byte <= data_len - 16`.
            let raw = unsafe {
                u64::from_be((data_ptr.add(byte_idx) as *const u64).read_unaligned())
            };
            let bits = raw << off;
            let start_ck = ck;
            let saved_s = cur_s;
            let mut bad: u8 = 0;

            macro_rules! tile {
                ($shift:expr) => {{
                    let k = if W == 7 {
                        ((bits >> $shift) as u8) as usize
                    } else {
                        ((bits >> $shift) as usize) & 0x7f
                    };
                    let row = unsafe { rows_ptr.add(k) };
                    let give_v = unsafe { _mm_load_si128((*row).give.as_ptr() as *const __m128i) };
                    let next_v = unsafe { _mm_load_si128((*row).next.as_ptr() as *const __m128i) };
                    let tok_x = _mm_shuffle_epi8(give_v, state_xmm);
                    let nxt_x = _mm_shuffle_epi8(next_v, state_xmm);
                    let tok = _mm_cvtsi128_si32(tok_x) as u8;
                    let s_next = _mm_cvtsi128_si32(nxt_x) as u8;
                    bad |= s_next;
                    let ent = if W == 7 {
                        cur_s | ((k as u8) & 0x80)
                    } else {
                        cur_s | (((k as u8) & 0x40) << 1)
                    };
                    let z = unsafe { *bank_ptr.add(tok as usize) };
                    let lo = unsafe { *low_ptr.add(ent as usize) };
                    let b0 = unsafe { *perm_ptr.add((z as u8).wrapping_add(lo) as usize) };
                    unsafe {
                        (chunk_ptr.add(ck) as *mut u64).write_unaligned((z & !0xffu64) | (b0 as u64));
                    }
                    ck += (z >> 56) as usize;
                    state_xmm = nxt_x;
                    cur_s = s_next;
                }};
            }

            if W == 7 {
                tile!(56);
                tile!(49);
                tile!(42);
                tile!(35);
                tile!(28);
                tile!(21);
                tile!(14);
                tile!(7);
            } else {
                tile!(57);
                tile!(51);
                tile!(45);
                tile!(39);
                tile!(33);
                tile!(27);
                tile!(21);
                tile!(15);
            }

            if (bad & 0x80) != 0 {
                return (LeafExit::Escape, byte_idx, start_ck, left, saved_s);
            }
            let emitted = ck - start_ck;
            if emitted >= left {
                return (LeafExit::Cut, byte_idx, start_ck, left, saved_s);
            }
            left -= emitted;
            byte_idx += W;
        }
    }

    /// Cold boundary-group exact replay for `Cut` and `Escape` exits from `decode_groups_leaf`.
    /// Replays the single 8-tile group starting at `group_at` with entering state `saved_s`,
    /// writes the exact `take` symbols at `chunk[start_ck..]`, and returns `(new_ck, new_at, new_left, hit_escape)`.
    #[cold]
    #[inline(never)]
    fn replay_boundary_group(
        &self,
        data: &[u8],
        byte_idx: usize,
        off: u32,
        group_at: usize,
        saved_s: u8,
        chunk: &mut [u8; CHUNK_LEN],
        start_ck: usize,
        left: usize,
    ) -> (usize, usize, usize, bool) {
        let raw = unsafe {
            u64::from_be((data.as_ptr().add(byte_idx) as *const u64).read_unaligned())
        };
        let bits = raw << off;
        let key_mask: u64 = (2 << W) - 1;
        let mut s = saved_s;
        let mut ck = start_ck;
        let mut ents = [0u8; 8];
        let mut toks = [0u8; 8];
        let mut hit_escape = false;

        for j in 0..8 {
            let k = ((bits >> (64 - (W + 1) - j * W)) & key_mask) as usize;
            let row = &self.rows[k];
            let col = (s & 15) as usize;
            let tok = row.give[col];
            let s_next = row.next[col];
            let ent = (s & 0x7f) | (((k >> W) as u8) << 7);
            ents[j] = ent;
            toks[j] = tok;

            let z = self.bank[tok as usize];
            let lo = self.low[ent as usize];
            let b0 = self.perm[(z as u8).wrapping_add(lo) as usize];
            let word = (z & !0xffu64) | (b0 as u64);
            unsafe {
                (chunk.as_mut_ptr().add(ck) as *mut u64).write_unaligned(word);
            }
            ck += (z >> 56) as usize;

            if (s_next & 0x80) != 0 {
                hit_escape = true;
                break;
            }
            s = s_next;
        }

        let emitted = ck - start_ck;
        let take = left.min(emitted);
        let new_ck = start_ck + take;
        let new_left = left - take;

        let new_at = if take == 0 {
            group_at - self.height[ents[0] as usize] as usize
        } else {
            let mut rem = take;
            let mut pos_ck = start_ck;
            let mut out_at = 0usize;
            for j in 0..8 {
                let c = (self.bank[toks[j] as usize] >> 56) as usize;
                if rem > c {
                    rem -= c;
                    pos_ck += c;
                } else {
                    let mut y = group_at + j * W - self.height[ents[j] as usize] as usize;
                    for m in 0..rem {
                        y += self.sym_len[chunk[pos_ck + m] as usize] as usize;
                    }
                    out_at = y;
                    break;
                }
            }
            out_at
        };

        (new_ck, new_at, new_left, hit_escape && new_left > 0)
    }

    /// Execute one coalesced selector run using the zero-spill SSSE3+BMI2 leaf + cold boundary wrapper.
    #[cfg(target_arch = "x86_64")]
    #[allow(clippy::too_many_arguments)]
    pub fn decode_run_fast<const STATS: bool>(
        &self,
        r_out: &mut Reg,
        data: &[u8],
        chunk: &mut [u8; CHUNK_LEN],
        patches: &mut Patches,
        ck_out: &mut usize,
        syms: &mut SymBuf,
        target: usize,
        stats: &mut FastStats,
    ) -> Result<(bool, usize), ErrorKind> {
        let mut at = r_out.bit_pos() as usize;
        let mut ck = *ck_out;
        let mut left = target;
        let data_len = data.len();
        let safe_end_byte = data_len.saturating_sub(16);

        while left > 0 {
            if at == 0 || ((at - 1) >> 3) >= safe_end_byte {
                *r_out = Reg::at(data, at as u64);
                *ck_out = ck;
                return Ok((false, left));
            }
            let base_bit = at - 1;
            let off = (base_bit & 7) as u32;
            let mut byte_idx = base_bit >> 3;
            let mut cur_s: u8 = 0;

            loop {
                // SAFETY: caller checked SSSE3+BMI2 before activating `FastOperandTable`.
                let (exit, new_byte_idx, new_ck, new_left, ret_s) = unsafe {
                    self.decode_groups_leaf(
                        data.as_ptr(),
                        byte_idx,
                        safe_end_byte,
                        off,
                        chunk.as_mut_ptr(),
                        ck,
                        left,
                        cur_s,
                    )
                };
                byte_idx = new_byte_idx;
                ck = new_ck;
                left = new_left;
                cur_s = ret_s;

                match exit {
                    LeafExit::Flush => {
                        patches.flush(&chunk[..ck], syms);
                        ck = 0;
                    }
                    LeafExit::NearEof => {
                        let cur_at = (byte_idx << 3) + (off as usize) + 1;
                        let prev_b = (data[(cur_at - 1) >> 3] >> (7 - ((cur_at - 1) & 7))) & 1;
                        let rewind = self.height[(cur_s as usize) | ((prev_b as usize) << 7)] as usize;
                        at = cur_at - rewind;
                        *r_out = Reg::at(data, at as u64);
                        *ck_out = ck;
                        return Ok((false, left));
                    }
                    LeafExit::Cut | LeafExit::Escape => {
                        let group_at = (byte_idx << 3) + (off as usize) + 1;
                        let (r_ck, r_at, r_left, need_esc) = self.replay_boundary_group(
                            data, byte_idx, off, group_at, cur_s, chunk, ck, left,
                        );
                        ck = r_ck;
                        at = r_at;
                        left = r_left;
                        if !need_esc {
                            break;
                        }
                        if STATS {
                            stats.escapes += 1;
                        }
                        let (sym, len) = self.decode_escape(data, at)?;
                        at += len;
                        if sym == self.eob {
                            patches.flush(&chunk[..ck], syms);
                            *ck_out = 0;
                            *r_out = Reg::at(data, at as u64);
                            return Ok((true, 0));
                        }
                        if ck > CHUNK_STOP {
                            patches.flush(&chunk[..ck], syms);
                            ck = 0;
                        }
                        if sym == 256 {
                            patches.push(ck);
                            chunk[ck] = 0;
                        } else {
                            chunk[ck] = sym as u8;
                        }
                        ck += 1;
                        left -= 1;
                        break;
                    }
                }
            }
        }

        if ck > CHUNK_STOP {
            patches.flush(&chunk[..ck], syms);
            ck = 0;
        }
        *ck_out = ck;
        *r_out = Reg::at(data, at as u64);
        Ok((false, 0))
    }

    /// Diagnostic-only recurrence loop (measures pure `vpshufb` `next` + `give` traversal speed
    /// with ZERO spelling, separating recurrence cost from spelling cost).
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx,bmi2")]
    #[inline(never)]
    pub unsafe fn diag_recurrence_only_leaf(
        &self,
        data_ptr: *const u8,
        mut byte_idx: usize,
        groups: usize,
        off: u32,
    ) -> u64 {
        let mut state_xmm = _mm_setzero_si128();
        let rows_ptr = self.rows.as_ptr();
        let mut acc = 0u64;
        if W == 7 {
            for _ in 0..groups {
                let raw = unsafe {
                    u64::from_be((data_ptr.add(byte_idx) as *const u64).read_unaligned())
                };
                let bits = raw << off;
                macro_rules! step7 {
                    ($shift:expr) => {{
                        let k = ((bits >> $shift) as u8) as usize;
                        let row = unsafe { rows_ptr.add(k) };
                        let give_v = unsafe { _mm_load_si128((*row).give.as_ptr() as *const __m128i) };
                        let next_v = unsafe { _mm_load_si128((*row).next.as_ptr() as *const __m128i) };
                        let tok_x = _mm_shuffle_epi8(give_v, state_xmm);
                        state_xmm = _mm_shuffle_epi8(next_v, state_xmm);
                        acc = acc.wrapping_add(_mm_cvtsi128_si32(tok_x) as u64);
                    }};
                }
                step7!(56);
                step7!(49);
                step7!(42);
                step7!(35);
                step7!(28);
                step7!(21);
                step7!(14);
                step7!(7);
                byte_idx += 7;
            }
        } else {
            for _ in 0..groups {
                let raw = unsafe {
                    u64::from_be((data_ptr.add(byte_idx) as *const u64).read_unaligned())
                };
                let bits = raw << off;
                macro_rules! step6 {
                    ($shift:expr) => {{
                        let k = ((bits >> $shift) & 0x7f) as usize;
                        let row = unsafe { rows_ptr.add(k) };
                        let give_v = unsafe { _mm_load_si128((*row).give.as_ptr() as *const __m128i) };
                        let next_v = unsafe { _mm_load_si128((*row).next.as_ptr() as *const __m128i) };
                        let tok_x = _mm_shuffle_epi8(give_v, state_xmm);
                        state_xmm = _mm_shuffle_epi8(next_v, state_xmm);
                        acc = acc.wrapping_add(_mm_cvtsi128_si32(tok_x) as u64);
                    }};
                }
                step6!(57);
                step6!(51);
                step6!(45);
                step6!(39);
                step6!(33);
                step6!(27);
                step6!(21);
                step6!(15);
                byte_idx += 6;
            }
        }
        acc.wrapping_add(_mm_cvtsi128_si32(state_xmm) as u64)
    }
}

/// Full paid Attempt 2 Rescue block scanner (`R1_w7_ov1_leaf` / `R2_w6_ov1_leaf`).
#[allow(clippy::too_many_arguments)]
pub fn scan_block_fast<const W: usize, const NROWS: usize, const STATS: bool>(
    br: &mut Bits,
    level: u32,
    syms: &mut SymBuf,
    sc: &mut FastOperandScratch<W, NROWS>,
    stats: &mut FastStats,
    build_ns: &mut u64,
    exec_ns: &mut u64,
    timing_split: bool,
) -> Result<ScanItem, ErrorKind> {
    let hdr = match parse_block_header_only(br, level, &mut sc.runs)? {
        HeaderOrEnd::End(c) => return Ok(ScanItem::End(c)),
        HeaderOrEnd::Block(h) => h,
    };

    let t0 = if timing_split {
        Some(std::time::Instant::now())
    } else {
        None
    };

    let use_operand_block = hdr.n_sel >= R2_BLOCK_SEL_GATE
        && std::is_x86_feature_detected!("avx")
        && std::is_x86_feature_detected!("bmi2");
    let build_pairs = hdr.n_sel >= PAIR_GATE_SEL;
    let build_triples = hdr.n_sel >= TRIPLE_GATE_SEL;

    // Count per-book selectors in O(n_runs) so rarely-used books use cheap stock Huff!
    let mut book_sels = [0usize; MAX_GROUPS];
    if use_operand_block {
        for &(g, n) in &sc.runs[..hdr.n_runs] {
            book_sels[g as usize] += n as usize;
        }
    }

    let mut any_stock_built = [false; MAX_GROUPS];
    let mut any_operand_active = false;
    for g in 0..hdr.n_groups {
        if (hdr.used_groups >> g) & 1 != 0 {
            if STATS {
                stats.books_used += 1;
            }
            if use_operand_block
                && book_sels[g] >= R2_BOOK_SEL_GATE
                && sc.op_tables[g].build_from_lens(&hdr.lens[g][..hdr.alpha], true)
            {
                any_operand_active = true;
                if STATS {
                    stats.books_operand += 1;
                    stats.ceiling_sum += sc.op_tables[g].ceiling as u64;
                }
            } else {
                sc.op_tables[g].active = false;
                sc.stock_tables[g].build_into(&hdr.lens[g][..hdr.alpha], build_pairs, build_triples);
                any_stock_built[g] = true;
                if STATS {
                    stats.books_fallback += 1;
                }
            }
        }
    }

    let t1 = if let Some(t0) = t0 {
        let now = std::time::Instant::now();
        *build_ns += now.duration_since(t0).as_nanos() as u64;
        Some(now)
    } else {
        None
    };

    if syms.bytes.capacity() < MAX_SYMS {
        syms.bytes.clear();
        syms.bytes.reserve(MAX_SYMS);
    } else {
        syms.bytes.clear();
    }
    syms.pos256.clear();

    let data = br.parts().0;
    if !any_operand_active {
        let (res, r) = crate::stock_u8::decode_runs_stock(
            &sc.stock_tables,
            &sc.runs[..hdr.n_runs],
            hdr.r,
            data,
            &mut sc.chunk,
            &mut sc.patches,
            syms,
        );
        br.set(r);
        if let Some(t1) = t1 {
            *exec_ns += t1.elapsed().as_nanos() as u64;
        }
        res?;
        return Ok(ScanItem::Block(ScannedBlock {
            crc: hdr.crc,
            orig_ptr: hdr.orig_ptr,
            seq_to_unseq: hdr.seq_to_unseq,
            eob: hdr.eob,
            max_len: hdr.max_len,
        }));
    }

    let data_len = data.len();
    let mut r = hdr.r;
    let mut ck = 0usize;
    sc.patches.clear();

    let mut run_res = Err(ErrorKind::SelectorOverrun);
    'runs: for &(g, n) in &sc.runs[..hdr.n_runs] {
        let gu = g as usize;
        let mut rem_syms = (n as usize) * GROUP;

        if sc.op_tables[gu].active {
            match sc.op_tables[gu].decode_run_fast::<STATS>(
                &mut r,
                data,
                &mut sc.chunk,
                &mut sc.patches,
                &mut ck,
                syms,
                rem_syms,
                stats,
            ) {
                Ok((true, _)) => {
                    run_res = Ok(());
                    break 'runs;
                }
                Ok((false, left)) => {
                    rem_syms = left;
                    if rem_syms == 0 {
                        continue 'runs;
                    }
                    if !any_stock_built[gu] {
                        sc.stock_tables[gu].build_into(
                            &hdr.lens[gu][..hdr.alpha],
                            build_pairs,
                            build_triples,
                        );
                        any_stock_built[gu] = true;
                    }
                }
                Err(e) => {
                    run_res = Err(e);
                    break 'runs;
                }
            }
        }

        let t = &sc.stock_tables[gu];
        let mut groups_rem = rem_syms / GROUP;
        let tail_rem = rem_syms % GROUP;
        while groups_rem > 0 {
            let need = groups_rem * 125 + 16;
            let (take, check_overran) = if r.pos.saturating_add(need) <= data_len {
                (groups_rem, false)
            } else {
                let safe_m = data_len.saturating_sub(r.pos.saturating_add(16)) / 125;
                if safe_m >= 1 {
                    (safe_m, false)
                } else {
                    (1, true)
                }
            };
            match t.decode_run(
                &mut r,
                data,
                &mut sc.chunk,
                &mut sc.patches,
                &mut ck,
                syms,
                take * GROUP,
            ) {
                Ok(true) => {
                    run_res = Ok(());
                    break 'runs;
                }
                Ok(false) => {}
                Err(e) => {
                    run_res = Err(e);
                    break 'runs;
                }
            }
            if check_overran && r.pos > data_len && r.overran(data) {
                run_res = Err(ErrorKind::Truncated);
                break 'runs;
            }
            groups_rem -= take;
        }
        if tail_rem > 0 {
            let mut br_tail = Bits::of(data, r);
            for _ in 0..tail_rem {
                let s = match t.decode_slow(&mut br_tail) {
                    Ok(s) => s,
                    Err(e) => {
                        r = br_tail.parts().1;
                        run_res = Err(e);
                        break 'runs;
                    }
                };
                if s == hdr.eob {
                    sc.patches.flush(&sc.chunk[..ck], syms);
                    r = br_tail.parts().1;
                    run_res = Ok(());
                    break 'runs;
                }
                if ck > CHUNK_STOP {
                    sc.patches.flush(&sc.chunk[..ck], syms);
                    ck = 0;
                }
                if s == 256 {
                    sc.patches.push(ck);
                    sc.chunk[ck] = 0;
                } else {
                    sc.chunk[ck] = s as u8;
                }
                ck += 1;
            }
            r = br_tail.parts().1;
            if r.pos > data_len && r.overran(data) {
                run_res = Err(ErrorKind::Truncated);
                break 'runs;
            }
        }
    }

    br.set(r);
    if let Some(t1) = t1 {
        *exec_ns += t1.elapsed().as_nanos() as u64;
    }

    run_res?;
    Ok(ScanItem::Block(ScannedBlock {
        crc: hdr.crc,
        orig_ptr: hdr.orig_ptr,
        seq_to_unseq: hdr.seq_to_unseq,
        eob: hdr.eob,
        max_len: hdr.max_len,
    }))
}
