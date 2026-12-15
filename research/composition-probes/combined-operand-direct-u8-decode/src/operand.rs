#![deny(unsafe_op_in_unsafe_fn)]
//! Direct-compiled fixed-address PSHUFB combined count-and-spelling operand decoder.
//!
//! Realises Persistent I's combined count-and-spelling operand (`45939f64:research/synthesis/operands/`)
//! with:
//! 1. Zero-search canonical prefix-DFS direct compiler (no `std::map`, no Pareto search,
//!    zero heap allocation per book).
//! 2. Inline direct `SymBuf` (`u8` + sparse `pos256`) emission inside the 8-tile group loop:
//!    eliminates receipt buffers, eliminates `population()` AVX2 counting (`n = ck - start_ck`),
//!    and eliminates 8-aligned count-pool rounding so a single 2 KiB `[u64; 256]` bank suffices
//!    at low escape rates.
//! 3. Both `pshufb-give` and `scalar-give` (Port-5 offloaded) execution kernels across
//!    window widths `W in {6, 7}` and overlap `OV in {true, false}`.
//! 4. Exact canonical escape handler (`EOB`, `sym == 256`, depth `> H`) and universal fallback
//!    to exact stock `Huff` for runt blocks, incomplete/oversubscribed codes, and pathological
//!    synthetic books.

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

/// Minimum selector count to compile operand tables (tiny runt blocks fall back to stock Huff).
pub const OPERAND_RUNT_GATE: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GiveMode {
    /// Both `next` and `give` use `vpshufb` + `pack` (mirrors `encoded.hpp`).
    Pshufb,
    /// `vpshufb` strictly for the 1-cycle `next` state recurrence; `give[k][s & 15]` is a
    /// scalar off-critical-path byte load (cuts Port-5 shuffle uops by ~3x).
    ScalarGive,
}

#[derive(Default, Clone, Copy, Debug)]
pub struct OperandStats {
    pub books_used: u64,
    pub books_operand: u64,
    pub books_fallback: u64,
    pub groups_fast: u64,
    pub groups_cut: u64,
    pub escapes: u64,
    pub ceiling_sum: u64,
}

#[repr(C, align(64))]
pub struct OperandTable<const W: usize, const OV: bool> {
    pub next: [[u8; 16]; 256],
    pub give: [[u8; 16]; 256],
    pub bank: [u64; 256],
    pub low: [u8; 256],
    pub perm: [u8; 256],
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
    pub n_cols_max: usize,
    pub active: bool,
}

impl<const W: usize, const OV: bool> Default for OperandTable<W, OV> {
    fn default() -> Self {
        Self {
            next: [[0; 16]; 256],
            give: [[0; 16]; 256],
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
            n_cols_max: 0,
            active: false,
        }
    }
}

/// Scratch holding both operand tables and stock fallback tables (for runt/non-fitting books
/// and near-EOF exact overrun parity).
pub struct OperandScratch<const W: usize, const OV: bool> {
    pub runs: Box<[(u8, u16); MAX_SELECTORS]>,
    pub op_tables: Box<[OperandTable<W, OV>; MAX_GROUPS]>,
    pub stock_tables: Box<[Huff; MAX_GROUPS]>,
    pub chunk: Box<[u8; CHUNK_LEN]>,
    pub patches: Box<Patches>,
}

impl<const W: usize, const OV: bool> Default for OperandScratch<W, OV> {
    fn default() -> Self {
        Self {
            runs: Box::new([(0u8, 0u16); MAX_SELECTORS]),
            op_tables: Box::new(std::array::from_fn(|_| OperandTable::default())),
            stock_tables: Box::new(std::array::from_fn(|_| Huff::default())),
            chunk: Box::new([0u8; CHUNK_LEN]),
            patches: Box::default(),
        }
    }
}

impl<const W: usize, const OV: bool> OperandTable<W, OV> {
    /// Direct zero-search compilation from canonical code lengths `lens`.
    /// Returns `true` if the combined-operand table was built and activated, or `false` if
    /// the caller should fall back to stock `Huff` (e.g., incomplete/oversubscribed code or
    /// no ceiling `H >= min_len` fits single-bank `<= 256` tokens and `<= 16` columns).
    pub fn build_from_lens(&mut self, lens: &[u8]) -> bool {
        debug_assert!(W == 6 || W == 7);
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

        // Verify Kraft completeness (incomplete/oversubscribed codes use stock Huff for exact
        // malformed-input parity).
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

        // Standard canonical base/limit/full_perm.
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

        // Build the full canonical binary tree ONCE on the stack (at most alpha - 1 <= 257
        // internal nodes). Leaves are encoded as -(2 + perm_idx), where perm_idx in 0..alpha.
        // Internal nodes are indices 0..n_nodes in BFS (depth-increasing, left-to-right) order.
        let mut full_child = [[-1i16; 2]; 258];
        let mut node_depth = [0u8; 258];
        let mut node_bit = [-1i8; 258];
        let mut n_nodes = 1usize;
        let mut level_start = 0usize;
        let mut level_end = 1usize;
        let mut perm_cursor = 0usize;

        for d in 1..=max_l {
            let c_d = counts[d] as usize;
            let next_start = n_nodes;
            let mut leaves_left = c_d;
            for parent in level_start..level_end {
                for b in 0..2 {
                    if leaves_left > 0 {
                        let sym = self.full_perm[perm_cursor];
                        if sym == eob || sym == 256 {
                            // EOB and literal 256 are always escapes.
                            full_child[parent][b] = -1;
                        } else {
                            full_child[parent][b] = -2 - (perm_cursor as i16);
                        }
                        perm_cursor += 1;
                        leaves_left -= 1;
                    } else {
                        let idx = n_nodes;
                        debug_assert!(idx < 258);
                        node_depth[idx] = d as u8;
                        node_bit[idx] = b as i8;
                        full_child[parent][b] = idx as i16;
                        n_nodes += 1;
                    }
                }
            }
            level_start = next_start;
            level_end = n_nodes;
        }

        // Precompute cumulative ordinary leaf count `n_ord[d]` at each depth and `live_map`
        // mapping perm_cursor -> live ordinal for each ceiling H (since ordinary leaves at
        // depth <= H are simply a prefix of the non-escape perm entries!).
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

        // Try ceilings H from max_l down to min_l; pick the deepest H that fits
        // `<= 16` PSHUFB columns and `<= 256` single-bank tokens.
        let mut eff_child = [[-1i16; 2]; 258];
        let mut sub_height = [0u8; 258];
        let mut sub_lo = [0u16; 258];
        let mut sub_shape = [0u16; 258];
        let mut sub_by = [[0u16; 8]; 258]; // up to W <= 7

        let mut chosen_h = 0usize;
        let mut chosen_first = [0usize; 8];
        let mut chosen_tokens = 0usize;
        let mut chosen_cols_max = 0usize;
        let mut n_shapes = 0usize;

        // Pre-allocate small scratch for shape dedup (at most 258 distinct shapes).
        let mut shape_keys = [0u32; 258];

        for h in (min_l..=max_l).rev() {
            if live_len_at_depth[h] == 0 {
                continue;
            }
            // Count active nodes with depth < h.
            let mut active_n = n_nodes;
            while active_n > 0 && (node_depth[active_n - 1] as usize) >= h {
                active_n -= 1;
            }
            if active_n == 0 {
                continue;
            }

            n_shapes = 0;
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
                        let p_ord = (-2 - raw_c) as usize;
                        let lord = live_ord_of_perm[p_ord];
                        debug_assert!(lord >= 0);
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
                continue;
            }

            // Compute single-bank token count `size`:
            // `tails[w]` = number of complete ordinary tuples from root of total bit length <= w.
            let mut tails = [0usize; 8];
            for w in 0..=W {
                let mut t = 1usize;
                for a in 1..=w {
                    let cnt_a = if a <= h { n_ord_at_depth[a] } else { 0 };
                    t += cnt_a * tails[w - a];
                }
                tails[w] = t;
            }
            let mut size = 1usize; // token 0 = 0 hits
            for d in 1..=W {
                size += (first[d] - first[d - 1]) * tails[W - d];
            }
            if size > 256 {
                continue;
            }

            // Count columns needed under the `height > W` singleton rule + 8-per-column split.
            // Max class id is `n_shapes + active_n + 2 <= 520`.
            let max_cid = n_shapes + active_n + 2;
            let cols_max = if OV {
                let mut cnt0 = [0u16; 520];
                let mut cnt1 = [0u16; 520];
                for i in 0..active_n {
                    if sub_height[i] == 0 {
                        continue;
                    }
                    let cid = if (sub_height[i] as usize) > W {
                        n_shapes + i + 1
                    } else {
                        sub_shape[i] as usize
                    };
                    let nb = node_bit[i];
                    if nb == -1 || nb == 0 {
                        cnt0[cid] += 1;
                    }
                    if nb == -1 || nb == 1 {
                        cnt1[cid] += 1;
                    }
                }
                let mut c0 = 0usize;
                let mut c1 = 0usize;
                for k in 0..max_cid {
                    if cnt0[k] > 0 {
                        c0 += (cnt0[k] as usize + 7) >> 3;
                    }
                    if cnt1[k] > 0 {
                        c1 += (cnt1[k] as usize + 7) >> 3;
                    }
                }
                c0.max(c1)
            } else {
                let mut cnt = [0u16; 520];
                for i in 0..active_n {
                    if sub_height[i] == 0 {
                        continue;
                    }
                    let cid = if (sub_height[i] as usize) > W {
                        n_shapes + i + 1
                    } else {
                        sub_shape[i] as usize
                    };
                    cnt[cid] += 1;
                }
                let mut c = 0usize;
                for k in 0..max_cid {
                    if cnt[k] > 0 {
                        c += (cnt[k] as usize + 7) >> 3;
                    }
                }
                c
            };

            if cols_max <= 16 {
                chosen_h = h;
                chosen_first = first;
                chosen_tokens = size;
                chosen_cols_max = cols_max;
                break;
            }
        }

        if chosen_h == 0 {
            return false;
        }

        // Count active nodes for `chosen_h`.
        let mut active_n = n_nodes;
        while active_n > 0 && (node_depth[active_n - 1] as usize) >= chosen_h {
            active_n -= 1;
        }

        // Assign states `state_of[a][node]` and columns `rep[a][col]` with root ALWAYS at state 0!
        let n_ov = if OV { 2 } else { 1 };
        let mut state_of = [[0u8; 258]; 2];
        let mut rep = [[0usize; 16]; 2];
        let mut nclass = [0usize; 2];

        // Group nodes by class id `cid` (using fixed linked-list buckets on the stack: zero heap!).
        let max_cid = n_shapes + active_n + 2;
        let root_cid = if (sub_height[0] as usize) > W {
            n_shapes + 1
        } else {
            sub_shape[0] as usize
        };

        for a in 0..n_ov {
            let mut head = [-1i16; 520];
            let mut tail_ll = [-1i16; 520];
            let mut next_ll = [-1i16; 258];
            for i in 0..active_n {
                if sub_height[i] == 0 {
                    continue;
                }
                if OV && node_bit[i] >= 0 && node_bit[i] != a as i8 {
                    continue;
                }
                let cid = if (sub_height[i] as usize) > W {
                    n_shapes + i + 1
                } else {
                    sub_shape[i] as usize
                };
                if head[cid] < 0 {
                    head[cid] = i as i16;
                    tail_ll[cid] = i as i16;
                } else {
                    next_ll[tail_ll[cid] as usize] = i as i16;
                    tail_ll[cid] = i as i16;
                }
            }

            // Pass 0: root's class first (so root `i == 0`, which is first in its bucket, gets
            // state 0 = col 0, slot 0). Pass 1: all remaining classes.
            for pass in 0..2 {
                let cid_range = if pass == 0 {
                    root_cid..root_cid + 1
                } else {
                    0..max_cid
                };
                for cid in cid_range {
                    if pass == 1 && cid == root_cid {
                        continue;
                    }
                    let mut cur = head[cid];
                    if cur < 0 {
                        continue;
                    }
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
            debug_assert!(nclass[a] <= 16);
            debug_assert_eq!(state_of[a][0], 0);
        }

        // Step 2: 1-bit transition DP for `tail[1..(1 << W)]` from root.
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
                    let a_idx = if OV { b } else { 0 };
                    tail_exit[mk] = state_of[a_idx][c as usize];
                    tail_later[mk] = tail_later[par];
                    tail_syms[mk] = tail_syms[par];
                    tail_cnt[mk] = tail_cnt[par];
                    tail_complete[mk] = false;
                }
            }
        }

        // Step 3: Populate single spelling bank `bank[0..chosen_tokens]` and `start[mk]`.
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

        // Step 4: Fill `next` and `give` directly by prefix-subtree DFS (every entry written once!).
        let mut stack = [(0usize, 0usize, 0usize); 16];
        for a in 0..n_ov {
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
                        let a_last = if OV { kp & 1 } else { 0 };
                        self.next[row][col] = state_of[a_last][node];
                        self.give[row][col] = 0;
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
                                    self.next[base_row | rem][col] = 0x80;
                                    self.give[base_row | rem][col] = 0;
                                }
                            } else if c < -1 {
                                let lord = (-2 - c) as usize;
                                let rel = (lord - p_lo) as u8;
                                let base_row = row_base | (nkp << rem_bits);
                                for rem in 0..span {
                                    let mk = t_base | rem;
                                    let row = base_row | rem;
                                    self.next[row][col] = tail_exit[mk];
                                    self.give[row][col] = start[tail_later[mk] as usize] + rel;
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
        self.n_cols_max = chosen_cols_max;
        self.active = true;
        true
    }

    /// Decode one escaped codeword starting at exact bit `at` in `data`.
    /// Returns `Ok((sym, bit_len))` or `Err(BadHuffmanCode)`.
    #[cold]
    #[inline(never)]
    pub fn decode_escape(&self, data: &[u8], at: usize) -> Result<(u16, usize), ErrorKind> {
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

    /// Exact bit-position recovery after taking `take` symbols (`0 <= take <= emitted`) from a
    /// group starting at bit `group_at` whose tiles entered with states `ents[0..8]` and
    /// emitted tokens `toks[0..8]`, with symbols already written into `chunk[start_ck..]`.
    #[inline(always)]
    fn recover_bit_pos(
        &self,
        group_at: usize,
        ents: [u8; 8],
        toks: [u8; 8],
        chunk: &[u8],
        start_ck: usize,
        take: usize,
    ) -> usize {
        if take == 0 {
            return group_at - self.height[ents[0] as usize] as usize;
        }
        let mut rem = take;
        let mut off = start_ck;
        for j in 0..8 {
            let c = (self.bank[toks[j] as usize] >> 56) as usize;
            if rem > c {
                rem -= c;
                off += c;
            } else {
                let mut y = group_at + j * W - self.height[ents[j] as usize] as usize;
                for k in 0..rem {
                    y += self.sym_len[chunk[off + k] as usize] as usize;
                }
                return y;
            }
        }
        unreachable!("take exceeded group count")
    }

    /// Execute one coalesced selector run of `target` symbols using the combined-operand table.
    ///
    /// # Safety
    /// Requires SSSE3 + AVX2 + BMI2 on x86_64 (checked once at block entry).
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "ssse3,avx2,bmi2")]
    #[allow(clippy::too_many_arguments)]
    pub unsafe fn decode_run_x86<const SCALAR_GIVE: bool, const STATS: bool>(
        &self,
        r_out: &mut Reg,
        data: &[u8],
        chunk: &mut [u8; CHUNK_LEN],
        patches: &mut Patches,
        ck_out: &mut usize,
        syms: &mut SymBuf,
        target: usize,
        stats: &mut OperandStats,
    ) -> Result<(bool, usize), ErrorKind> {
        let mut at = r_out.bit_pos() as usize;
        let mut ck = *ck_out;
        let mut left = target;
        let data_len = data.len();
        let safe_end_byte = data_len.saturating_sub(16);
        let group_bits = 8 * W;
        let key_mask: u64 = if OV { (2 << W) - 1 } else { (1 << W) - 1 };

        let next_ptr = self.next.as_ptr() as *const __m128i;
        let give_ptr = self.give.as_ptr() as *const u8;
        let bank_ptr = self.bank.as_ptr();
        let low_ptr = self.low.as_ptr();
        let perm_ptr = self.perm.as_ptr();
        let chunk_ptr = chunk.as_mut_ptr();

        while left > 0 {
            let start_byte = if OV {
                at.saturating_sub(1) >> 3
            } else {
                at >> 3
            };
            if (OV && at == 0) || start_byte >= safe_end_byte {
                *r_out = Reg::at(data, at as u64);
                *ck_out = ck;
                return Ok((false, left));
            }

            let mut state_xmm = _mm_setzero_si128();
            let mut cur_s: u8 = 0;
            let base_bit = if OV { at - 1 } else { at };
            let off = (base_bit & 7) as u32;
            let mut byte_idx = base_bit >> 3;

            loop {
                if byte_idx >= safe_end_byte {
                    let rewind = if OV {
                        let prev_b = (data[(at - 1) >> 3] >> (7 - ((at - 1) & 7))) & 1;
                        self.height[(cur_s as usize) | ((prev_b as usize) << 7)] as usize
                    } else {
                        self.height[cur_s as usize] as usize
                    };
                    at -= rewind;
                    *r_out = Reg::at(data, at as u64);
                    *ck_out = ck;
                    return Ok((false, left));
                }

                if ck > CHUNK_STOP {
                    patches.flush(&chunk[..ck], syms);
                    ck = 0;
                }

                let raw = unsafe {
                    u64::from_be((data.as_ptr().add(byte_idx) as *const u64).read_unaligned())
                };
                let bits = raw << off;

                let k0 = ((bits >> (64 - (if OV { W + 1 } else { W }))) & key_mask) as usize;
                let k1 = ((bits >> (64 - W - (if OV { W + 1 } else { W }))) & key_mask) as usize;
                let k2 = ((bits >> (64 - 2 * W - (if OV { W + 1 } else { W }))) & key_mask) as usize;
                let k3 = ((bits >> (64 - 3 * W - (if OV { W + 1 } else { W }))) & key_mask) as usize;
                let k4 = ((bits >> (64 - 4 * W - (if OV { W + 1 } else { W }))) & key_mask) as usize;
                let k5 = ((bits >> (64 - 5 * W - (if OV { W + 1 } else { W }))) & key_mask) as usize;
                let k6 = ((bits >> (64 - 6 * W - (if OV { W + 1 } else { W }))) & key_mask) as usize;
                let k7 = ((bits >> (64 - 7 * W - (if OV { W + 1 } else { W }))) & key_mask) as usize;

                let (ents, toks, nxts, any_bad): ([u8; 8], [u8; 8], [u8; 8], u8) =
                    if SCALAR_GIVE {
                        let s0 = cur_s;
                        let st1 = unsafe { _mm_shuffle_epi8(_mm_load_si128(next_ptr.add(k0)), state_xmm) };
                        let s1 = _mm_cvtsi128_si32(st1) as u8;
                        let st2 = unsafe { _mm_shuffle_epi8(_mm_load_si128(next_ptr.add(k1)), st1) };
                        let s2 = _mm_cvtsi128_si32(st2) as u8;
                        let st3 = unsafe { _mm_shuffle_epi8(_mm_load_si128(next_ptr.add(k2)), st2) };
                        let s3 = _mm_cvtsi128_si32(st3) as u8;
                        let st4 = unsafe { _mm_shuffle_epi8(_mm_load_si128(next_ptr.add(k3)), st3) };
                        let s4 = _mm_cvtsi128_si32(st4) as u8;
                        let st5 = unsafe { _mm_shuffle_epi8(_mm_load_si128(next_ptr.add(k4)), st4) };
                        let s5 = _mm_cvtsi128_si32(st5) as u8;
                        let st6 = unsafe { _mm_shuffle_epi8(_mm_load_si128(next_ptr.add(k5)), st5) };
                        let s6 = _mm_cvtsi128_si32(st6) as u8;
                        let st7 = unsafe { _mm_shuffle_epi8(_mm_load_si128(next_ptr.add(k6)), st6) };
                        let s7 = _mm_cvtsi128_si32(st7) as u8;
                        let st8 = unsafe { _mm_shuffle_epi8(_mm_load_si128(next_ptr.add(k7)), st7) };
                        let s8 = _mm_cvtsi128_si32(st8) as u8;
                        state_xmm = st8;
                        cur_s = s8;

                        let any_bad = (s1 | s2 | s3 | s4 | s5 | s6 | s7 | s8) & 0x80;

                        let t0 = unsafe { *give_ptr.add((k0 << 4) | (s0 as usize & 15)) };
                        let t1 = unsafe { *give_ptr.add((k1 << 4) | (s1 as usize & 15)) };
                        let t2 = unsafe { *give_ptr.add((k2 << 4) | (s2 as usize & 15)) };
                        let t3 = unsafe { *give_ptr.add((k3 << 4) | (s3 as usize & 15)) };
                        let t4 = unsafe { *give_ptr.add((k4 << 4) | (s4 as usize & 15)) };
                        let t5 = unsafe { *give_ptr.add((k5 << 4) | (s5 as usize & 15)) };
                        let t6 = unsafe { *give_ptr.add((k6 << 4) | (s6 as usize & 15)) };
                        let t7 = unsafe { *give_ptr.add((k7 << 4) | (s7 as usize & 15)) };

                        let ents = if OV {
                            [
                                (s0 & 0x7f) | (((k0 >> W) as u8) << 7),
                                (s1 & 0x7f) | (((k1 >> W) as u8) << 7),
                                (s2 & 0x7f) | (((k2 >> W) as u8) << 7),
                                (s3 & 0x7f) | (((k3 >> W) as u8) << 7),
                                (s4 & 0x7f) | (((k4 >> W) as u8) << 7),
                                (s5 & 0x7f) | (((k5 >> W) as u8) << 7),
                                (s6 & 0x7f) | (((k6 >> W) as u8) << 7),
                                (s7 & 0x7f) | (((k7 >> W) as u8) << 7),
                            ]
                        } else {
                            [s0, s1, s2, s3, s4, s5, s6, s7]
                        };
                        (ents, [t0, t1, t2, t3, t4, t5, t6, t7], [s1, s2, s3, s4, s5, s6, s7, s8], any_bad)
                    } else {
                        let give_m = give_ptr as *const __m128i;
                        let st0 = state_xmm;
                        let g0 = unsafe { _mm_shuffle_epi8(_mm_load_si128(give_m.add(k0)), st0) };
                        let st1 = unsafe { _mm_shuffle_epi8(_mm_load_si128(next_ptr.add(k0)), st0) };
                        let g1 = unsafe { _mm_shuffle_epi8(_mm_load_si128(give_m.add(k1)), st1) };
                        let st2 = unsafe { _mm_shuffle_epi8(_mm_load_si128(next_ptr.add(k1)), st1) };
                        let g2 = unsafe { _mm_shuffle_epi8(_mm_load_si128(give_m.add(k2)), st2) };
                        let st3 = unsafe { _mm_shuffle_epi8(_mm_load_si128(next_ptr.add(k2)), st2) };
                        let g3 = unsafe { _mm_shuffle_epi8(_mm_load_si128(give_m.add(k3)), st3) };
                        let st4 = unsafe { _mm_shuffle_epi8(_mm_load_si128(next_ptr.add(k3)), st3) };
                        let g4 = unsafe { _mm_shuffle_epi8(_mm_load_si128(give_m.add(k4)), st4) };
                        let st5 = unsafe { _mm_shuffle_epi8(_mm_load_si128(next_ptr.add(k4)), st4) };
                        let g5 = unsafe { _mm_shuffle_epi8(_mm_load_si128(give_m.add(k5)), st5) };
                        let st6 = unsafe { _mm_shuffle_epi8(_mm_load_si128(next_ptr.add(k5)), st5) };
                        let g6 = unsafe { _mm_shuffle_epi8(_mm_load_si128(give_m.add(k6)), st6) };
                        let st7 = unsafe { _mm_shuffle_epi8(_mm_load_si128(next_ptr.add(k6)), st6) };
                        let g7 = unsafe { _mm_shuffle_epi8(_mm_load_si128(give_m.add(k7)), st7) };
                        let st8 = unsafe { _mm_shuffle_epi8(_mm_load_si128(next_ptr.add(k7)), st7) };
                        state_xmm = st8;

                        let s0 = cur_s;
                        let s1 = _mm_cvtsi128_si32(st1) as u8;
                        let s2 = _mm_cvtsi128_si32(st2) as u8;
                        let s3 = _mm_cvtsi128_si32(st3) as u8;
                        let s4 = _mm_cvtsi128_si32(st4) as u8;
                        let s5 = _mm_cvtsi128_si32(st5) as u8;
                        let s6 = _mm_cvtsi128_si32(st6) as u8;
                        let s7 = _mm_cvtsi128_si32(st7) as u8;
                        let s8 = _mm_cvtsi128_si32(st8) as u8;
                        cur_s = s8;

                        let t0 = _mm_cvtsi128_si32(g0) as u8;
                        let t1 = _mm_cvtsi128_si32(g1) as u8;
                        let t2 = _mm_cvtsi128_si32(g2) as u8;
                        let t3 = _mm_cvtsi128_si32(g3) as u8;
                        let t4 = _mm_cvtsi128_si32(g4) as u8;
                        let t5 = _mm_cvtsi128_si32(g5) as u8;
                        let t6 = _mm_cvtsi128_si32(g6) as u8;
                        let t7 = _mm_cvtsi128_si32(g7) as u8;

                        let any_bad = (s1 | s2 | s3 | s4 | s5 | s6 | s7 | s8) & 0x80;
                        let ents = if OV {
                            [
                                (s0 & 0x7f) | (((k0 >> W) as u8) << 7),
                                (s1 & 0x7f) | (((k1 >> W) as u8) << 7),
                                (s2 & 0x7f) | (((k2 >> W) as u8) << 7),
                                (s3 & 0x7f) | (((k3 >> W) as u8) << 7),
                                (s4 & 0x7f) | (((k4 >> W) as u8) << 7),
                                (s5 & 0x7f) | (((k5 >> W) as u8) << 7),
                                (s6 & 0x7f) | (((k6 >> W) as u8) << 7),
                                (s7 & 0x7f) | (((k7 >> W) as u8) << 7),
                            ]
                        } else {
                            [s0, s1, s2, s3, s4, s5, s6, s7]
                        };
                        (ents, [t0, t1, t2, t3, t4, t5, t6, t7], [s1, s2, s3, s4, s5, s6, s7, s8], any_bad)
                    };

                if any_bad == 0 {
                    let start_ck = ck;
                    macro_rules! emit_tile {
                        ($j:expr) => {{
                            let z = unsafe { *bank_ptr.add(toks[$j] as usize) };
                            let lo = unsafe { *low_ptr.add(ents[$j] as usize) };
                            let b0 = unsafe { *perm_ptr.add((z as u8).wrapping_add(lo) as usize) };
                            let word = (z & !0xffu64) | (b0 as u64);
                            unsafe { (chunk_ptr.add(ck) as *mut u64).write_unaligned(word) };
                            ck += (z >> 56) as usize;
                        }};
                    }
                    emit_tile!(0);
                    emit_tile!(1);
                    emit_tile!(2);
                    emit_tile!(3);
                    emit_tile!(4);
                    emit_tile!(5);
                    emit_tile!(6);
                    emit_tile!(7);

                    let emitted = ck - start_ck;
                    if emitted < left {
                        left -= emitted;
                        at += group_bits;
                        byte_idx += W;
                        if STATS {
                            stats.groups_fast += 1;
                        }
                        continue;
                    }
                    if STATS {
                        stats.groups_cut += 1;
                    }
                    let take = left;
                    ck = start_ck + take;
                    at = self.recover_bit_pos(at, ents, toks, chunk, start_ck, take);
                    left = 0;
                    break;
                } else {
                    let mut stop_j = 0usize;
                    while stop_j < 8 && (nxts[stop_j] & 0x80) == 0 {
                        stop_j += 1;
                    }
                    let start_ck = ck;
                    let mut clipped_toks = [0u8; 8];
                    for j in 0..=stop_j {
                        let t = toks[j];
                        clipped_toks[j] = t;
                        let z = unsafe { *bank_ptr.add(t as usize) };
                        let lo = unsafe { *low_ptr.add(ents[j] as usize) };
                        let b0 = unsafe { *perm_ptr.add((z as u8).wrapping_add(lo) as usize) };
                        let word = (z & !0xffu64) | (b0 as u64);
                        unsafe { (chunk_ptr.add(ck) as *mut u64).write_unaligned(word) };
                        ck += (z >> 56) as usize;
                    }
                    let emitted = ck - start_ck;
                    let take = left.min(emitted);
                    ck = start_ck + take;
                    at = self.recover_bit_pos(at, ents, clipped_toks, chunk, start_ck, take);
                    left -= take;
                    if left == 0 {
                        if STATS {
                            stats.groups_cut += 1;
                        }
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

        if ck > CHUNK_STOP {
            patches.flush(&chunk[..ck], syms);
            ck = 0;
        }
        *ck_out = ck;
        *r_out = Reg::at(data, at as u64);
        Ok((false, 0))
    }

    /// Exhaustive self-check against bit-by-bit canonical descent on every `(a, p, key)` for
    /// unit / verification testing.
    pub fn self_verify_against_lens(&self, lens: &[u8]) -> Result<u64, String> {
        if !self.active {
            return Ok(0);
        }
        // Independently reconstruct pruned tree from canonical codes and verify every single
        // row/col transition and spelling!
        let alpha = lens.len();
        let eob = (alpha - 1) as u16;
        let mut counts = [0i32; MAX_CODE_LEN];
        let mut max_l = 0usize;
        for &l in lens {
            counts[l as usize] += 1;
            max_l = max_l.max(l as usize);
        }
        let mut pos = [0u16; MAX_CODE_LEN];
        let mut acc = 0usize;
        for d in 1..MAX_CODE_LEN {
            pos[d] = acc as u16;
            acc += counts[d] as usize;
        }
        let mut perm = [0u16; MAX_ALPHA];
        for (j, &l) in lens.iter().enumerate() {
            let idx = pos[l as usize] as usize;
            perm[idx] = j as u16;
            pos[l as usize] = (idx + 1) as u16;
        }
        // Build full canonical code table for each symbol.
        let mut sym_code = [0u32; MAX_ALPHA];
        let mut code = 0u32;
        let mut p_idx = 0usize;
        for d in 1..=max_l {
            for _ in 0..counts[d] {
                let s = perm[p_idx] as usize;
                sym_code[s] = code;
                code += 1;
                p_idx += 1;
            }
            code <<= 1;
        }
        // Build a simple trie for all ordinary symbols of length <= self.ceiling.
        #[derive(Clone, Copy)]
        struct TNode {
            child: [i16; 2],
            depth: u8,
            bit: i8,
        }
        let mut nodes = vec![TNode {
            child: [-1, -1],
            depth: 0,
            bit: -1,
        }];
        let mut live_syms = Vec::<u8>::new();
        for d in 1..=self.ceiling {
            for s in 0..alpha {
                if lens[s] as usize == d && (s as u16) != eob && s != 256 {
                    let c = sym_code[s];
                    let mut v = 0usize;
                    for k in (1..d).rev() {
                        let b = ((c >> k) & 1) as usize;
                        if nodes[v].child[b] < 0 {
                            let idx = nodes.len();
                            nodes.push(TNode {
                                child: [-1, -1],
                                depth: (d - k) as u8,
                                bit: b as i8,
                            });
                            nodes[v].child[b] = idx as i16;
                        }
                        v = nodes[v].child[b] as usize;
                    }
                    let lb = (c & 1) as usize;
                    let ord = live_syms.len();
                    live_syms.push(s as u8);
                    nodes[v].child[lb] = -2 - (ord as i16);
                }
            }
        }
        // Traverse reachable states from root by BFS on the actual compiled `next` table,
        // verifying that every reachable `(s, key)` produces the EXACT same symbols and exit
        // state as descending the reference trie!
        let mut visited = [[false; 256]; 2];
        let mut q_state = std::collections::VecDeque::<(usize, u8, usize)>::new();
        // (prev_bit_for_ov, state_byte, ref_node_idx)
        visited[0][0] = true;
        q_state.push_back((0, 0, 0));
        if OV {
            visited[1][0] = true;
            q_state.push_back((1, 0, 0));
        }
        let win_len = 1usize << W;
        let mut checks = 0u64;
        while let Some((a, s, ref_p)) = q_state.pop_front() {
            let s_full = (s as usize) | (if OV { a << 7 } else { 0 });
            if self.height[s_full] != nodes[ref_p].depth {
                return Err(format!(
                    "height mismatch at state {s_full}: got {}, want {}",
                    self.height[s_full], nodes[ref_p].depth
                ));
            }
            for key in 0..win_len {
                let mut p = ref_p;
                let mut ref_syms = [0u8; 8];
                let mut ref_hits = 0usize;
                let mut ref_esc = false;
                for i in (0..W).rev() {
                    let bit = (key >> i) & 1;
                    let c = nodes[p].child[bit];
                    if c == -1 {
                        ref_esc = true;
                        break;
                    } else if c < -1 {
                        let ord = (-2 - c) as usize;
                        ref_syms[ref_hits] = live_syms[ord];
                        ref_hits += 1;
                        p = 0;
                    } else {
                        p = c as usize;
                    }
                }
                let row = (if OV { a << W } else { 0 }) | key;
                let col = (s & 15) as usize;
                let got_next = self.next[row][col];
                let got_tok = self.give[row][col];
                let z = self.bank[got_tok as usize];
                let got_hits = (z >> 56) as usize;
                if got_hits != ref_hits {
                    return Err(format!(
                        "hits mismatch a={a} s={s} key={key}: got {got_hits}, want {ref_hits}"
                    ));
                }
                if got_hits > 0 {
                    let lo = self.low[s_full];
                    let b0 = self.perm[(z as u8).wrapping_add(lo) as usize];
                    let word = (z & !0xffu64) | (b0 as u64);
                    for h_i in 0..got_hits {
                        let got_b = ((word >> (8 * h_i)) & 0xff) as u8;
                        if got_b != ref_syms[h_i] {
                            return Err(format!(
                                "sym[{h_i}] mismatch a={a} s={s} key={key}: got {got_b}, want {}",
                                ref_syms[h_i]
                            ));
                        }
                    }
                }
                if ref_esc {
                    if (got_next & 0x80) == 0 {
                        return Err(format!(
                            "missing escape flag a={a} s={s} key={key}: got_next={got_next}"
                        ));
                    }
                } else {
                    if (got_next & 0x80) != 0 {
                        return Err(format!(
                            "spurious escape flag a={a} s={s} key={key}: got_next={got_next}"
                        ));
                    }
                    let next_a = if OV { key & 1 } else { 0 };
                    if !visited[next_a][got_next as usize] {
                        visited[next_a][got_next as usize] = true;
                        q_state.push_back((next_a, got_next, p));
                    }
                }
                checks += 1;
            }
        }
        Ok(checks)
    }
}

/// Full paid block scan using the direct-compiled combined operand decoder (`W`, `OV`, `mode`).
#[allow(clippy::too_many_arguments)]
pub fn scan_block_operand<const W: usize, const OV: bool, const SCALAR_GIVE: bool, const STATS: bool>(
    br: &mut Bits,
    level: u32,
    syms: &mut SymBuf,
    sc: &mut OperandScratch<W, OV>,
    stats: &mut OperandStats,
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

    let use_operand_block = hdr.n_sel >= OPERAND_RUNT_GATE
        && std::is_x86_feature_detected!("ssse3")
        && std::is_x86_feature_detected!("avx2")
        && std::is_x86_feature_detected!("bmi2");
    let build_pairs = hdr.n_sel >= PAIR_GATE_SEL;
    let build_triples = hdr.n_sel >= TRIPLE_GATE_SEL;

    let mut any_stock_built = [false; MAX_GROUPS];
    for g in 0..hdr.n_groups {
        if (hdr.used_groups >> g) & 1 != 0 {
            if STATS {
                stats.books_used += 1;
            }
            if use_operand_block && sc.op_tables[g].build_from_lens(&hdr.lens[g][..hdr.alpha]) {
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
    let data_len = data.len();
    let mut r = hdr.r;
    let mut ck = 0usize;
    sc.patches.clear();

    let mut run_res = Err(ErrorKind::SelectorOverrun);
    'runs: for &(g, n) in &sc.runs[..hdr.n_runs] {
        let gu = g as usize;
        let mut rem_syms = (n as usize) * GROUP;

        if sc.op_tables[gu].active {
            // SAFETY: SSSE3+AVX2+BMI2 checked above before activating operand tables.
            match unsafe {
                sc.op_tables[gu].decode_run_x86::<SCALAR_GIVE, STATS>(
                    &mut r,
                    data,
                    &mut sc.chunk,
                    &mut sc.patches,
                    &mut ck,
                    syms,
                    rem_syms,
                    stats,
                )
            } {
                Ok((true, _)) => {
                    run_res = Ok(());
                    break 'runs;
                }
                Ok((false, left)) => {
                    rem_syms = left;
                    if rem_syms == 0 {
                        continue 'runs;
                    }
                    // Near-EOF tail: lazily build stock Huff for this group once and finish cleanly!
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

        // Stock fallback (for runt blocks, non-fitting books, or near-EOF tail).
        // Handle arbitrary `rem_syms` (not necessarily a multiple of GROUP when finishing a near-EOF tail).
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
            // Decode exact `tail_rem` symbols via stock canonical decode_slow/lut.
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
                    ck = 0;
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
