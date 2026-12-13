#![forbid(unsafe_code)]
//! Exact canonical Huffman trie construction and Myhill-Nerode quotient minimisation.
//!
//! Computes:
//! - Full length-and-EOB quotient `Q` (merging internal prefixes with identical leaf-arrival
//!   and EOB/BAD continuation behaviour, forgetting non-EOB symbol names).
//! - Zero-cut quotient `Z = {root} U {delta(s, 0) : s in Q} \ {TERM}`, where any bitstring
//!   ending in `0` is closed on `Z U {TERM}`.

pub const MAX_CODE_LEN: usize = 20;
pub const MAX_ALPHA: usize = 258;

/// Transition out of a trie or quotient state on one bit (`0` or `1`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BitStep {
    /// Stay inside trie/quotient at `next_state`, emitting 0 symbols.
    Internal(u16),
    /// Complete a non-EOB codeword, returning to root (`0`), emitting 1 symbol.
    Leaf,
    /// Complete `EOB` or hit an invalid/incomplete code prefix: transition to absorbing `TERM`.
    Term,
}

/// Minimised DFA quotient for a single canonical bzip2 Huffman table.
#[derive(Clone, Debug)]
pub struct HuffQuotient {
    /// Total number of non-terminal states in `Q` (root is always `0`).
    pub q_len: usize,
    /// Terminal absorbing state id (`q_len`).
    pub term_id: u16,
    /// Transitions for every state `0..=q_len` on bit `0` and bit `1`.
    pub trans: Vec<[BitStep; 2]>,
    /// Zero-cut state indices in `Q` (root `0` is always at `z_states[0]`).
    pub z_states: Vec<u16>,
    /// Mapping from `Q` state id -> index in `Z` (`0..z_states.len()`), or `u8::MAX` if not in `Z`.
    pub q_to_z: Vec<u8>,
    /// Number of raw internal trie nodes before minimisation.
    pub raw_internal_nodes: usize,
    /// True if Kraft sum == 2^20 (complete code).
    pub is_complete: bool,
    /// Minimum and maximum code lengths.
    pub min_len: u8,
    pub max_len: u8,
}

impl HuffQuotient {
    /// Build the exact canonical Huffman trie and its minimal Myhill-Nerode quotient from
    /// bzip2 code lengths `lens[0..alpha]` (where `alpha - 1` is `EOB`).
    /// Returns `None` if code lengths are invalid (empty, length outside `1..=20`, or
    /// oversubscribed Kraft sum > 2^20).
    pub fn build(lens: &[u8]) -> Option<Self> {
        let alpha = lens.len();
        if !(3..=MAX_ALPHA).contains(&alpha) {
            return None;
        }
        let eob = alpha - 1;
        let mut counts = [0u32; MAX_CODE_LEN + 1];
        let mut min_l = MAX_CODE_LEN + 1;
        let mut max_l = 0usize;
        for &l in lens {
            let lu = l as usize;
            if lu == 0 || lu > MAX_CODE_LEN {
                return None;
            }
            counts[lu] += 1;
            if lu < min_l {
                min_l = lu;
            }
            if lu > max_l {
                max_l = lu;
            }
        }
        // Check Kraft inequality: sum counts[l] * 2^(20 - l) <= 2^20.
        let mut kraft: u64 = 0;
        for (l, &c) in counts.iter().enumerate().take(max_l + 1).skip(min_l) {
            kraft += (c as u64) << (MAX_CODE_LEN - l);
        }
        if kraft > (1u64 << MAX_CODE_LEN) {
            return None;
        }
        let is_complete = kraft == (1u64 << MAX_CODE_LEN);

        // Canonical starting code for each length.
        let mut first_code = [0u32; MAX_CODE_LEN + 1];
        let mut code = 0u32;
        for l in min_l..=max_l {
            first_code[l] = code;
            code = (code + counts[l]) << 1;
        }

        // Build explicit binary trie of internal nodes (node 0 = root).
        // Default unpopulated edges are `BitStep::Term` (incomplete code -> BadHuffmanCode).
        let mut trie: Vec<[BitStep; 2]> = Vec::with_capacity(alpha.min(258) + 8);
        trie.push([BitStep::Term, BitStep::Term]);
        let mut next_code = first_code;
        for (sym, &l) in lens.iter().enumerate() {
            let lu = l as usize;
            let cw = next_code[lu];
            next_code[lu] += 1;
            let mut node = 0usize;
            for shift in (1..lu).rev() {
                let b = ((cw >> shift) & 1) as usize;
                node = match trie[node][b] {
                    BitStep::Internal(nxt) => nxt as usize,
                    BitStep::Term => {
                        let nid = trie.len() as u16;
                        trie.push([BitStep::Term, BitStep::Term]);
                        trie[node][b] = BitStep::Internal(nid);
                        nid as usize
                    }
                    BitStep::Leaf => return None, // oversubscribed prefix
                };
            }
            let last_b = (cw & 1) as usize;
            if trie[node][last_b] != BitStep::Term {
                return None;
            }
            trie[node][last_b] = if sym == eob {
                BitStep::Term
            } else {
                BitStep::Leaf
            };
        }

        let raw_n = trie.len();
        // Partition refinement (Moore minimisation) over `0..raw_n`.
        // Initial class: all internal nodes start in class 0; distinct outcomes on (bit 0, bit 1)
        // immediately separate them on iteration 1.
        let mut class = vec![0u16; raw_n];
        let mut num_classes = 1usize;
        let mut sigs: Vec<((u8, u16, u8, u16), usize)> = Vec::with_capacity(raw_n);
        let mut next_class = vec![0u16; raw_n];

        loop {
            sigs.clear();
            for (u, edges) in trie.iter().enumerate() {
                let s0 = match edges[0] {
                    BitStep::Internal(v) => (0u8, class[v as usize]),
                    BitStep::Leaf => (1u8, class[0]),
                    BitStep::Term => (2u8, 0),
                };
                let s1 = match edges[1] {
                    BitStep::Internal(v) => (0u8, class[v as usize]),
                    BitStep::Leaf => (1u8, class[0]),
                    BitStep::Term => (2u8, 0),
                };
                sigs.push(((s0.0, s0.1, s1.0, s1.1), u));
            }
            sigs.sort_unstable_by_key(|&(k, _)| k);
            let mut c = 0u16;
            for i in 0..raw_n {
                if i > 0 && sigs[i].0 != sigs[i - 1].0 {
                    c += 1;
                }
                next_class[sigs[i].1] = c;
            }
            let new_num = (c as usize) + 1;
            // Ensure root (node 0) always keeps class id 0 by swapping if needed.
            let root_c = next_class[0];
            if root_c != 0 {
                for x in &mut next_class {
                    if *x == 0 {
                        *x = root_c;
                    } else if *x == root_c {
                        *x = 0;
                    }
                }
            }
            class.copy_from_slice(&next_class);
            if new_num == num_classes {
                break;
            }
            num_classes = new_num;
        }

        let q_len = num_classes;
        let term_id = q_len as u16;
        let mut trans = vec![[BitStep::Term, BitStep::Term]; q_len + 1];
        let mut filled = vec![false; q_len];
        for (u, edges) in trie.iter().enumerate() {
            let cu = class[u] as usize;
            if filled[cu] {
                continue;
            }
            filled[cu] = true;
            for b in 0..2 {
                trans[cu][b] = match edges[b] {
                    BitStep::Internal(v) => BitStep::Internal(class[v as usize]),
                    BitStep::Leaf => BitStep::Leaf,
                    BitStep::Term => BitStep::Term,
                };
            }
        }
        trans[q_len] = [BitStep::Term, BitStep::Term];

        // Compute zero-cut state set Z = {0} U {delta(s, 0) : s in Q} \ {TERM}.
        let mut in_z = vec![false; q_len];
        in_z[0] = true;
        for edges in trans.iter().take(q_len) {
            match edges[0] {
                BitStep::Internal(v) => in_z[v as usize] = true,
                BitStep::Leaf => in_z[0] = true,
                BitStep::Term => {}
            }
        }
        let mut z_states = Vec::with_capacity(16);
        let mut q_to_z = vec![u8::MAX; q_len + 1];
        z_states.push(0u16);
        q_to_z[0] = 0;
        for (q, &present) in in_z.iter().enumerate().skip(1) {
            if present {
                q_to_z[q] = z_states.len() as u8;
                z_states.push(q as u16);
            }
        }

        Some(Self {
            q_len,
            term_id,
            trans,
            z_states,
            q_to_z,
            raw_internal_nodes: raw_n,
            is_complete,
            min_len: min_l as u8,
            max_len: max_l as u8,
        })
    }

    /// Advance one bit from a `Q` state (`0..=term_id`), returning `(next_q_state, emitted_sym)`.
    #[inline(always)]
    pub fn step_q(&self, state: u16, bit: u8) -> (u16, u8) {
        if state == self.term_id {
            return (self.term_id, 0);
        }
        match self.trans[state as usize][bit as usize] {
            BitStep::Internal(v) => (v, 0),
            BitStep::Leaf => (0, 1),
            BitStep::Term => (self.term_id, 0),
        }
    }

    /// Run `nbits` MSB-first bits from `bits` (in high bits of `u32`, i.e., bit `0` is `bits >> 31`
    /// or low `nbits` MSB-first) starting at `Q` state `start`.
    /// Here `val` holds the `nbits` bits in its LOW `nbits` positions (MSB first: bit `nbits-1` first).
    #[inline(always)]
    pub fn run_bits_q(&self, mut state: u16, val: u32, nbits: u32) -> (u16, u8) {
        let mut syms = 0u8;
        for shift in (0..nbits).rev() {
            let b = ((val >> shift) & 1) as u8;
            let (ns, inc) = self.step_q(state, b);
            state = ns;
            syms += inc;
        }
        (state, syms)
    }
}
