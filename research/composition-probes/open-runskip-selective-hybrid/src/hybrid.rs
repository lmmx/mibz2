//! Unified Open-run-skipping + selective partial contraction engines:
//!   - `HybridOpenMap` (V1 prebuilt rescue of #2257 Q1 & V3a online Open + pruned selective trie)
//!   - `CompleteTop3Map` (tau=1 complete `top_3gram_flat_c32` 1-lane ceiling reference)
//!   - `V2` single-pass width-gated Open induction (`limit = 0, 1, 3, 7, 16, 32` x `±top3`)
//!   - `V3b` zero-extra-width post-Open short-word 2-hop inline contraction with L1d pair cache
//!
//! Standalone `#![forbid(unsafe_code)]` module.

use crate::open_core::{emit_fwd, long_word, repeat, OpenCore, INLINE, LONG};
use crate::selective_trie::{Discovery, PrunedShortcuts};

const TAG: u32 = 1 << 31;
const K_LANES: usize = 16;
const INLINE32: usize = 32;

/// Structural & visit telemetry for a hybrid Open + selective shortcut block.
#[derive(Clone, Copy, Debug, Default)]
#[allow(dead_code)]
pub struct HybridTelemetry {
    pub m_base: u64,
    pub m_top3: u64,
    pub short_hits: u64,
    pub short_bytes: u64,
    pub open_fb_steps: u64,
    pub open_fb_bytes: u64,
    pub total_visits: u64,
    pub u1_short_bytes: u64,
    pub rep_bytes: u64,
    pub open_base_bytes: u64,
    pub shortcut_dict_bytes: u64,
    pub wide: bool,
}

/// Persistent unified Open-run-skipping + selective `top_3gram` hybrid representation.
///
/// Every row `x in A_base = A_open(L) U I(top_3gram) U {orig_ptr}` has a rank in `0..m`.
/// For `u in I(top_3gram) U {orig_ptr}` with an active selective shortcut, `edges[top3_ranks[u]]`
/// jumps directly to `top3_ranks[target_u[u]]` spelling the shortcut word; all other rows use
/// their exact Open-run-skipping edge. Zero branch between shortcut and fallback in the consumer.
#[derive(Default)]
pub struct HybridOpenMap {
    pub n: usize,
    pub m: usize,
    pub mark: u32,
    pub bits: u32,
    pub wide: bool,
    pub edges: Vec<u32>,
    pub extra: Vec<u32>,
    pub spelling: Vec<u8>,
    pub inline16: Vec<[u8; INLINE]>,
    pub lens: Vec<u8>,
    pub top3_ranks: Vec<u32>,
    pub shortcut_code_start: u32,
    pub open_base_bytes: usize,
    pub shortcut_dict_bytes: usize,
}

impl HybridOpenMap {
    pub fn rep_bytes(&self) -> usize {
        self.edges.len() * 4
            + self.extra.len() * 4
            + self.spelling.len()
            + self.inline16.len() * INLINE
            + self.lens.len()
    }

    /// Build a standalone persistent `HybridOpenMap` by cloning an `OpenCore` base and
    /// patching `PrunedShortcuts` directly into its unified edge/dictionary tables.
    #[allow(clippy::too_many_arguments)]
    pub fn from_open_and_shortcuts(
        open: &OpenCore,
        n: usize,
        m: usize,
        mark: u32,
        bits: u32,
        wide_in: bool,
        top3_ranks: &[u32],
        sc: &PrunedShortcuts,
    ) -> Self {
        let mut h = HybridOpenMap {
            n,
            m,
            mark,
            bits,
            wide: wide_in,
            edges: open.edges[..m].to_vec(),
            extra: if wide_in {
                open.extra[..m].to_vec()
            } else {
                Vec::new()
            },
            spelling: open.spelling.clone(),
            inline16: open.inline16.clone(),
            lens: open.lens.clone(),
            top3_ranks: top3_ranks.to_vec(),
            shortcut_code_start: open.lens.len() as u32,
            open_base_bytes: open.rep_len_bytes(m),
            shortcut_dict_bytes: 0,
        };
        patch_shortcuts_into_tables(
            &mut h.edges,
            &mut h.extra,
            &mut h.spelling,
            &mut h.inline16,
            &mut h.lens,
            m,
            bits,
            &mut h.wide,
            top3_ranks,
            sc,
            &mut h.shortcut_dict_bytes,
        );
        h
    }

    /// Exact zero-branch 1-lane emission with Theorem 1 boundary truncation and periodic repeat.
    pub fn emit_1lane(&self, out: &mut Vec<u8>) {
        emit_unified_1lane(
            &self.edges,
            &self.extra,
            &self.spelling,
            &self.inline16,
            &self.lens,
            self.n,
            self.m,
            self.mark,
            self.bits,
            out,
        );
    }

    /// Exact zero-branch 4-lane emission sampling `K_LANES` anchors uniformly from `top3_ranks`.
    /// Falls back safely to `emit_1lane` on multi-cycle/periodic/small blocks.
    pub fn emit_4lane(&mut self, lane_bufs: &mut [Vec<u8>; 4], out: &mut Vec<u8>) {
        emit_unified_4lane(
            &mut self.edges,
            &self.extra,
            &self.spelling,
            &self.inline16,
            &self.lens,
            &self.top3_ranks,
            self.n,
            self.m,
            self.mark,
            self.bits,
            lane_bufs,
            out,
        );
    }

    /// Walk the marked orbit once (offline census) to measure exact shortcut vs Open-fallback visits.
    pub fn orbit_telemetry(&self) -> HybridTelemetry {
        let mut tel = HybridTelemetry {
            m_base: self.m as u64,
            m_top3: self.top3_ranks.len() as u64,
            rep_bytes: self.rep_bytes() as u64,
            open_base_bytes: self.open_base_bytes as u64,
            shortcut_dict_bytes: self.shortcut_dict_bytes as u64,
            wide: self.wide,
            ..HybridTelemetry::default()
        };
        if self.n == 0 || self.m == 0 {
            return tel;
        }
        let mask = (1u32 << self.bits) - 1;
        let sc_start = self.shortcut_code_start as usize;
        let mut freq = vec![0u32; self.lens.len()];
        let mut j = self.mark;
        let mut at = 0usize;
        for _ in 0..=self.m {
            let edge = self.edges[j as usize];
            let code = if self.extra.is_empty() {
                (edge >> self.bits) as usize
            } else {
                self.extra[j as usize] as usize
            };
            let wlen = if self.lens[code] != LONG {
                usize::from(self.lens[code])
            } else {
                long_word(&self.inline16[code], &self.spelling).len()
            };
            let emit_len = wlen.min(self.n - at);
            freq[code] += 1;
            tel.total_visits += 1;
            if code >= sc_start {
                tel.short_hits += 1;
                tel.short_bytes += emit_len as u64;
            } else {
                tel.open_fb_steps += 1;
                tel.open_fb_bytes += emit_len as u64;
            }
            at += emit_len;
            j = edge & mask;
            if at >= self.n || j == self.mark {
                break;
            }
        }
        for (code, &cnt) in freq.iter().enumerate().skip(sc_start) {
            if cnt == 1 {
                let wlen = if self.lens[code] != LONG {
                    usize::from(self.lens[code])
                } else {
                    long_word(&self.inline16[code], &self.spelling).len()
                };
                if wlen > 1 {
                    tel.u1_short_bytes += wlen as u64;
                }
            }
        }
        tel
    }

    /// V4a oracle compaction: remove all bypassed/unvisited Open anchors and all unused
    /// dictionary words, preserving original ascending BWT rank order (no orbit-linearisation
    /// cheat) so dead-anchor bloat is isolated cleanly from the visit floor.
    pub fn compact_active(&self) -> Self {
        if self.n == 0 || self.m == 0 {
            return Self::default();
        }
        let mask = (1u32 << self.bits) - 1;
        let is_wide_in = !self.extra.is_empty();
        let mut active_rank = vec![false; self.m];
        let mut used_code = vec![false; self.lens.len()];

        let mut j = self.mark;
        let mut at = 0usize;
        for _ in 0..=self.m {
            let ju = j as usize;
            if active_rank[ju] {
                break;
            }
            active_rank[ju] = true;
            let edge = self.edges[ju];
            let code = if is_wide_in {
                self.extra[ju] as usize
            } else {
                (edge >> self.bits) as usize
            };
            used_code[code] = true;
            let wlen = if self.lens[code] != LONG {
                usize::from(self.lens[code])
            } else {
                long_word(&self.inline16[code], &self.spelling).len()
            };
            at += wlen.min(self.n - at);
            j = edge & mask;
            if at >= self.n || j == self.mark {
                break;
            }
        }

        // Renumber active ranks in ascending original BWT rank order.
        let mut old_to_new_rank = vec![u32::MAX; self.m];
        let mut new_m = 0u32;
        for (old_r, &act) in active_rank.iter().enumerate() {
            if act {
                old_to_new_rank[old_r] = new_m;
                new_m += 1;
            }
        }
        let m_act = new_m as usize;
        let new_bits = (u32::BITS - (m_act.saturating_sub(1) as u32).leading_zeros()).max(1);

        // Compact dictionary to used codes only.
        let mut old_to_new_code = vec![u32::MAX; self.lens.len()];
        let mut new_inline16: Vec<[u8; INLINE]> = Vec::new();
        let mut new_lens: Vec<u8> = Vec::new();
        let mut new_spelling: Vec<u8> = Vec::new();
        let mut new_sc_start = u32::MAX;
        for (old_c, &used) in used_code.iter().enumerate() {
            if !used {
                continue;
            }
            if old_c >= self.shortcut_code_start as usize && new_sc_start == u32::MAX {
                new_sc_start = new_lens.len() as u32;
            }
            let nc = new_lens.len() as u32;
            old_to_new_code[old_c] = nc;
            let l = self.lens[old_c];
            if l != LONG {
                new_inline16.push(self.inline16[old_c]);
                new_lens.push(l);
            } else {
                let w = long_word(&self.inline16[old_c], &self.spelling);
                let start = new_spelling.len() as u32;
                new_spelling.extend_from_slice(w);
                let end = new_spelling.len() as u32;
                let mut slot = [0u8; INLINE];
                slot[0..4].copy_from_slice(&start.to_le_bytes());
                slot[4..8].copy_from_slice(&end.to_le_bytes());
                new_inline16.push(slot);
                new_lens.push(LONG);
            }
        }
        if new_sc_start == u32::MAX {
            new_sc_start = new_lens.len() as u32;
        }

        let max_narrow = ((u32::MAX >> 1) >> new_bits) as usize;
        let new_wide = !new_lens.is_empty() && (new_lens.len() - 1) > max_narrow;
        let mut new_edges = vec![0u32; m_act];
        let mut new_extra = if new_wide {
            vec![0u32; m_act]
        } else {
            Vec::new()
        };

        for old_r in 0..self.m {
            let nr = old_to_new_rank[old_r];
            if nr == u32::MAX {
                continue;
            }
            let edge = self.edges[old_r];
            let old_dst = (edge & mask) as usize;
            let old_c = if is_wide_in {
                self.extra[old_r] as usize
            } else {
                (edge >> self.bits) as usize
            };
            let new_dst = old_to_new_rank[old_dst];
            let nc = old_to_new_code[old_c];
            debug_assert!(new_dst != u32::MAX && nc != u32::MAX);
            if new_wide {
                new_edges[nr as usize] = new_dst;
                new_extra[nr as usize] = nc;
            } else {
                new_edges[nr as usize] = new_dst | (nc << new_bits);
            }
        }

        let new_top3: Vec<u32> = self
            .top3_ranks
            .iter()
            .filter_map(|&r| {
                let nr = old_to_new_rank[r as usize];
                if nr != u32::MAX {
                    Some(nr)
                } else {
                    None
                }
            })
            .collect();

        Self {
            n: self.n,
            m: m_act,
            mark: old_to_new_rank[self.mark as usize],
            bits: new_bits,
            wide: new_wide,
            edges: new_edges,
            extra: new_extra,
            spelling: new_spelling,
            inline16: new_inline16,
            lens: new_lens,
            top3_ranks: new_top3,
            shortcut_code_start: new_sc_start,
            open_base_bytes: self.open_base_bytes,
            shortcut_dict_bytes: self.shortcut_dict_bytes,
        }
    }
}

/// Patch `PrunedShortcuts` directly into `(edges, extra, spelling, inline16, lens)`.
#[allow(clippy::too_many_arguments)]
pub fn patch_shortcuts_into_tables(
    edges: &mut [u32],
    extra: &mut Vec<u32>,
    spelling: &mut Vec<u8>,
    inline16: &mut Vec<[u8; INLINE]>,
    lens: &mut Vec<u8>,
    m: usize,
    bits: u32,
    wide: &mut bool,
    top3_ranks: &[u32],
    sc: &PrunedShortcuts,
    shortcut_dict_bytes_out: &mut usize,
) {
    let sc_words = sc.spans.len();
    if sc_words == 0 {
        *shortcut_dict_bytes_out = 0;
        return;
    }

    let base_inline_len = inline16.len();
    let base_spelling_len = spelling.len();

    // Check if adding `sc_words` overflows 31 - bits (keeping bit 31 free for 4-lane TAG).
    let total_codes = base_inline_len + sc_words;
    let max_narrow_code = ((u32::MAX >> 1) >> bits) as usize;
    let mask = (1u32 << bits) - 1;
    if !*wide && total_codes - 1 > max_narrow_code {
        *wide = true;
        extra.resize(m, 0);
        for i in 0..m {
            let e = edges[i];
            extra[i] = e >> bits;
            edges[i] = e & mask;
        }
    }

    // Append each distinct shortcut word ONCE into (inline16, lens, spelling).
    inline16.reserve(sc_words);
    lens.reserve(sc_words);
    spelling.reserve(sc.spelling.len());
    let sc_base_code = base_inline_len as u32;
    for w_idx in 0..sc_words {
        let w = sc.word_slice(w_idx as u32);
        let mut slot = [0u8; INLINE];
        if w.len() <= INLINE {
            slot[..w.len()].copy_from_slice(w);
            inline16.push(slot);
            lens.push(w.len() as u8);
        } else {
            let start = spelling.len() as u32;
            spelling.extend_from_slice(w);
            let end = spelling.len() as u32;
            slot[0..4].copy_from_slice(&start.to_le_bytes());
            slot[4..8].copy_from_slice(&end.to_le_bytes());
            inline16.push(slot);
            lens.push(LONG);
        }
    }

    *shortcut_dict_bytes_out =
        (inline16.len() - base_inline_len) * (INLINE + 1) + (spelling.len() - base_spelling_len);

    // Overwrite `edges[top3_ranks[u]]` for every anchor `u` with a shortcut.
    let m3 = sc.m_anchors as usize;
    if *wide {
        for u in 0..m3 {
            let wcode = sc.word_code[u];
            if wcode != u32::MAX {
                let rank = top3_ranks[u] as usize;
                let dst_rank = top3_ranks[sc.target_u[u] as usize];
                edges[rank] = dst_rank;
                extra[rank] = sc_base_code + wcode;
            }
        }
    } else {
        for u in 0..m3 {
            let wcode = sc.word_code[u];
            if wcode != u32::MAX {
                let rank = top3_ranks[u] as usize;
                let dst_rank = top3_ranks[sc.target_u[u] as usize];
                edges[rank] = dst_rank | ((sc_base_code + wcode) << bits);
            }
        }
    }
}

/// Zero-branch 1-lane emission over unified Open/Hybrid tables.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn emit_unified_1lane(
    edges: &[u32],
    extra: &[u32],
    spelling: &[u8],
    inline16: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    m: usize,
    mark: u32,
    bits: u32,
    out: &mut Vec<u8>,
) {
    out.resize(n + INLINE, 0);
    let mut at = 0usize;
    let mask = (1u32 << bits) - 1;
    let mut j = mark;
    let is_wide = !extra.is_empty();
    for _ in 0..m {
        let edge = edges[j as usize];
        let code = if is_wide {
            extra[j as usize] as usize
        } else {
            (edge >> bits) as usize
        };
        let len = lens[code];
        if len != LONG {
            let l = usize::from(len);
            if at + INLINE <= out.len() {
                out[at..at + INLINE].copy_from_slice(&inline16[code]);
            } else {
                let take = l.min(n.saturating_sub(at));
                out[at..at + take].copy_from_slice(&inline16[code][..take]);
            }
            at += l;
        } else {
            let w = long_word(&inline16[code], spelling);
            let take = w.len().min(n.saturating_sub(at));
            out[at..at + take].copy_from_slice(&w[..take]);
            at += take;
        }
        j = edge & mask;
        if j == mark || at >= n {
            break;
        }
    }
    out.truncate(at.min(n));
    if out.len() < n {
        repeat(n, out);
    }
}

/// Zero-branch 4-lane emission sampling `K_LANES` anchors uniformly from `anchor_pool`
/// (which is `top3_ranks` for hybrid maps, guaranteeing every sampled anchor sits on the
/// contracted orbit of any single-cycle BWT). Handles both `!wide` and `wide` tables.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn emit_unified_4lane(
    edges: &mut [u32],
    extra: &[u32],
    spelling: &[u8],
    inline16: &[[u8; INLINE]],
    lens: &[u8],
    anchor_pool: &[u32],
    n: usize,
    m: usize,
    mark: u32,
    bits: u32,
    lane_bufs: &mut [Vec<u8>; 4],
    out: &mut Vec<u8>,
) {
    if n < 4096 || anchor_pool.len() < K_LANES * 4 {
        emit_unified_1lane(
            edges, extra, spelling, inline16, lens, n, m, mark, bits, out,
        );
        return;
    }

    let is_wide = !extra.is_empty();
    let mask = (1u32 << bits) - 1;
    let code_mask = (u32::MAX >> 1) >> bits;

    // Select K_LANES distinct anchors from `anchor_pool`, with anchors[0] = mark.
    let mut anchors = [0u32; K_LANES];
    anchors[0] = mark;
    let pool_len = anchor_pool.len();
    let step = (pool_len / K_LANES).max(1);
    let mut count = 1usize;
    let mut idx = step % pool_len;
    let mut tries = 0usize;
    while count < K_LANES && tries < pool_len {
        let cand = anchor_pool[idx];
        if !anchors[..count].contains(&cand) {
            anchors[count] = cand;
            count += 1;
        }
        idx = (idx + step + 1) % pool_len;
        tries += 1;
    }
    if count < K_LANES {
        emit_unified_1lane(
            edges, extra, spelling, inline16, lens, n, m, mark, bits, out,
        );
        return;
    }

    for &a in &anchors {
        edges[a as usize] |= TAG;
    }

    let find_anchor = |v: u32| -> usize {
        for (i, &a) in anchors.iter().enumerate() {
            if a == v {
                return i;
            }
        }
        usize::MAX
    };

    let init_cap = (n / 2).max(4096) + INLINE;
    for lb in lane_bufs.iter_mut() {
        if lb.len() < init_cap {
            lb.resize(init_cap, 0);
        }
    }

    let mut seg_meta = [(0usize, 0usize, 0usize, usize::MAX); K_LANES];
    let mut next_anchor = 0usize;
    let mut lane_active = [false; 4];
    let mut lane_anc = [0usize; 4];
    let mut lane_u = [0u32; 4];
    let mut lane_e = [0u32; 4];
    let mut lane_start = [0usize; 4];
    let mut lane_at = [0usize; 4];
    let mut active_cnt = 0usize;
    let mut total_steps = 0usize;
    let mut total_bytes = 0usize;
    let mut aborted = false;

    for l in 0..4 {
        lane_active[l] = true;
        lane_anc[l] = next_anchor;
        let u = anchors[next_anchor];
        lane_u[l] = u;
        lane_e[l] = edges[u as usize];
        lane_start[l] = 0;
        lane_at[l] = 0;
        next_anchor += 1;
        active_cnt += 1;
    }

    #[inline(always)]
    fn write_word(
        c: usize,
        buf: &mut Vec<u8>,
        at: &mut usize,
        inline16: &[[u8; INLINE]],
        lens: &[u8],
        spelling: &[u8],
    ) -> usize {
        let len = lens[c];
        if len != LONG {
            let l = usize::from(len);
            if *at + INLINE > buf.len() {
                buf.resize(*at + INLINE + 16384, 0);
            }
            buf[*at..*at + INLINE].copy_from_slice(&inline16[c]);
            *at += l;
            l
        } else {
            let w = long_word(&inline16[c], spelling);
            if *at + w.len() + INLINE > buf.len() {
                buf.resize(*at + w.len() + INLINE + 16384, 0);
            }
            buf[*at..*at + w.len()].copy_from_slice(w);
            *at += w.len();
            w.len()
        }
    }

    while active_cnt > 0 && !aborted {
        if active_cnt == 4 {
            let (s0, rest) = lane_bufs.split_at_mut(1);
            let (s1, rest) = rest.split_at_mut(1);
            let (s2, s3) = rest.split_at_mut(1);
            let buf0 = &mut s0[0];
            let buf1 = &mut s1[0];
            let buf2 = &mut s2[0];
            let buf3 = &mut s3[0];

            let mut u0 = lane_u[0];
            let mut u1 = lane_u[1];
            let mut u2 = lane_u[2];
            let mut u3 = lane_u[3];
            let mut e0 = lane_e[0];
            let mut e1 = lane_e[1];
            let mut e2 = lane_e[2];
            let mut e3 = lane_e[3];
            let mut a0 = lane_at[0];
            let mut a1 = lane_at[1];
            let mut a2 = lane_at[2];
            let mut a3 = lane_at[3];

            loop {
                let (c0, c1, c2, c3) = if is_wide {
                    (
                        extra[u0 as usize] as usize,
                        extra[u1 as usize] as usize,
                        extra[u2 as usize] as usize,
                        extra[u3 as usize] as usize,
                    )
                } else {
                    (
                        ((e0 >> bits) & code_mask) as usize,
                        ((e1 >> bits) & code_mask) as usize,
                        ((e2 >> bits) & code_mask) as usize,
                        ((e3 >> bits) & code_mask) as usize,
                    )
                };

                let v0 = e0 & mask;
                let v1 = e1 & mask;
                let v2 = e2 & mask;
                let v3 = e3 & mask;

                e0 = edges[v0 as usize];
                e1 = edges[v1 as usize];
                e2 = edges[v2 as usize];
                e3 = edges[v3 as usize];

                let b0 = write_word(c0, buf0, &mut a0, inline16, lens, spelling);
                let b1 = write_word(c1, buf1, &mut a1, inline16, lens, spelling);
                let b2 = write_word(c2, buf2, &mut a2, inline16, lens, spelling);
                let b3 = write_word(c3, buf3, &mut a3, inline16, lens, spelling);
                u0 = v0;
                u1 = v1;
                u2 = v2;
                u3 = v3;
                total_steps += 4;
                total_bytes += b0 + b1 + b2 + b3;

                if total_steps > m || total_bytes > n {
                    aborted = true;
                    break;
                }

                if ((e0 | e1 | e2 | e3) as i32) < 0 {
                    lane_u = [u0, u1, u2, u3];
                    lane_e = [e0, e1, e2, e3];
                    lane_at = [a0, a1, a2, a3];
                    for l in 0..4 {
                        if (lane_e[l] as i32) < 0 {
                            let ai = lane_anc[l];
                            let end_anc = find_anchor(lane_u[l]);
                            if end_anc == usize::MAX {
                                aborted = true;
                                break;
                            }
                            seg_meta[ai] = (l, lane_start[l], lane_at[l] - lane_start[l], end_anc);
                            if next_anchor < K_LANES {
                                lane_anc[l] = next_anchor;
                                let nu = anchors[next_anchor];
                                lane_u[l] = nu;
                                lane_e[l] = edges[nu as usize];
                                lane_start[l] = lane_at[l];
                                next_anchor += 1;
                            } else {
                                lane_active[l] = false;
                                active_cnt -= 1;
                            }
                        }
                    }
                    break;
                }
            }
        } else {
            for l in 0..4 {
                if !lane_active[l] {
                    continue;
                }
                let mut u = lane_u[l];
                let mut e = lane_e[l];
                let mut a = lane_at[l];
                let buf = &mut lane_bufs[l];
                loop {
                    let c = if is_wide {
                        extra[u as usize] as usize
                    } else {
                        ((e >> bits) & code_mask) as usize
                    };
                    let v = e & mask;
                    e = edges[v as usize];
                    let wb = write_word(c, buf, &mut a, inline16, lens, spelling);
                    u = v;
                    total_steps += 1;
                    total_bytes += wb;
                    if total_steps > m || total_bytes > n {
                        aborted = true;
                        break;
                    }
                    if (e as i32) < 0 {
                        let ai = lane_anc[l];
                        let end_anc = find_anchor(u);
                        if end_anc == usize::MAX {
                            aborted = true;
                            break;
                        }
                        seg_meta[ai] = (l, lane_start[l], a - lane_start[l], end_anc);
                        lane_u[l] = u;
                        lane_at[l] = a;
                        lane_active[l] = false;
                        active_cnt -= 1;
                        break;
                    }
                }
                if aborted {
                    break;
                }
            }
        }
    }

    for &a in &anchors {
        edges[a as usize] &= !TAG;
    }

    if aborted || total_bytes != n {
        emit_unified_1lane(
            edges, extra, spelling, inline16, lens, n, m, mark, bits, out,
        );
        return;
    }

    out.resize(n, 0);
    let mut pos = 0usize;
    let mut cur = 0usize;
    let mut visited = 0usize;
    for _ in 0..K_LANES {
        let (l, start, len, nxt) = seg_meta[cur];
        if nxt == usize::MAX || pos + len > n {
            emit_unified_1lane(
                edges, extra, spelling, inline16, lens, n, m, mark, bits, out,
            );
            return;
        }
        out[pos..pos + len].copy_from_slice(&lane_bufs[l][start..start + len]);
        pos += len;
        cur = nxt;
        visited += 1;
        if cur == 0 {
            break;
        }
    }
    if cur != 0 || pos != n || visited != K_LANES {
        emit_unified_1lane(
            edges, extra, spelling, inline16, lens, n, m, mark, bits, out,
        );
        return;
    }
    out.truncate(n);
}

/// Complete `top_3gram_flat_c32` 1-lane ceiling reference (matching #2109/#2257/#2262).
#[derive(Default)]
pub struct CompleteTop3Map {
    pub n: usize,
    pub m: usize,
    pub mark: u32,
    pub bits: u32,
    pub edges: Vec<u32>,
    pub extra: Vec<u32>,
    pub spans: Vec<u64>,
    pub spelling: Vec<u8>,
}

impl CompleteTop3Map {
    pub fn from_complete_shortcuts(disc: &Discovery, sc: &PrunedShortcuts) -> Self {
        let m = sc.m_anchors as usize;
        let bits = (u32::BITS - (m.saturating_sub(1) as u32).leading_zeros()).max(1);
        let wide = !sc.spans.is_empty() && (sc.spans.len() - 1) > (u32::MAX >> bits) as usize;
        let mut edges = vec![0u32; m];
        let mut extra = if wide { vec![0u32; m] } else { Vec::new() };
        for u in 0..m {
            let dst = sc.target_u[u];
            let code = sc.word_code[u];
            debug_assert!(code != u32::MAX, "complete top_3gram missing anchor {}", u);
            if wide {
                edges[u] = dst;
                extra[u] = code;
            } else {
                edges[u] = dst | (code << bits);
            }
        }
        let mut spelling = sc.spelling.clone();
        spelling.resize(spelling.len() + INLINE32, 0);
        Self {
            n: disc.n as usize,
            m,
            mark: disc.mark_anchor(),
            bits,
            edges,
            extra,
            spans: sc.spans.clone(),
            spelling,
        }
    }

    pub fn rep_bytes(&self) -> usize {
        self.edges.len() * 4 + self.extra.len() * 4 + self.spans.len() * 8 + self.spelling.len()
    }

    #[inline(never)]
    pub fn emit_c32_1lane(&self, out: &mut Vec<u8>) {
        out.resize(self.n + INLINE32, 0);
        let mut at = 0usize;
        let mask = (1u32 << self.bits) - 1;
        let mut j = self.mark;
        let is_wide = !self.extra.is_empty();
        for _ in 0..self.m {
            let edge = self.edges[j as usize];
            let code = if is_wide {
                self.extra[j as usize] as usize
            } else {
                (edge >> self.bits) as usize
            };
            let sp = self.spans[code];
            let start = sp as u32 as usize;
            let len = (sp >> 32) as usize;
            if len <= INLINE32 {
                out[at..at + INLINE32].copy_from_slice(&self.spelling[start..start + INLINE32]);
            } else {
                let take = len.min(self.n.saturating_sub(at));
                out[at..at + take].copy_from_slice(&self.spelling[start..start + take]);
            }
            at += len;
            j = edge & mask;
            if j == self.mark || at >= self.n {
                break;
            }
        }
        out.truncate(at.min(self.n));
        if out.len() < self.n {
            repeat(self.n, out);
        }
    }
}

/// V3b: Zero-extra-width post-Open short-word 2-hop inline contraction with a fixed 32 KiB
/// L1d direct-mapped `(code_a, code_b) -> merged_code` cache.
///
/// Tags `K_LANES` anchors first (so no contraction ever jumps over a 4-lane anchor), then
/// contracts `a -> b -> c` into `a -> c` whenever `b` is untagged, `a != b`, `c != a`,
/// `len(w_a) + len(w_b) <= max_merged_len <= 16`, and either `(code_a, code_b)` hits the
/// direct-mapped cache or a free `!wide` dictionary code slot remains.
/// Returns `(contracted_edges, new_dict_entries)`.
pub struct TwoHopScratch {
    cache_key: Vec<u64>,
    cache_val: Vec<u32>,
}

impl Default for TwoHopScratch {
    fn default() -> Self {
        Self {
            cache_key: vec![u64::MAX; 4096],
            cache_val: vec![0; 4096],
        }
    }
}

impl TwoHopScratch {
    pub fn scratch_bytes(&self) -> usize {
        self.cache_key.len() * 8 + self.cache_val.len() * 4
    }
}

/// Run V3b online: OpenCore(limit) + 2-hop short-word inline contraction + 4-lane walk.
#[allow(clippy::too_many_arguments)]
pub fn apply_open_short_2hop_and_emit(
    core: &mut OpenCore,
    n: usize,
    m: usize,
    mark: u32,
    bits: u32,
    wide: bool,
    max_merged_len: u8,
    scratch: &mut TwoHopScratch,
    out: &mut Vec<u8>,
) -> (u64, u64) {
    debug_assert!(max_merged_len as usize <= INLINE);
    if wide || m < K_LANES * 4 || n < 4096 {
        emit_fwd(
            &core.edges[..m],
            &core.extra,
            &core.spelling,
            &core.inline16,
            &core.lens,
            n,
            mark,
            bits,
            out,
        );
        return (0, 0);
    }

    let max_code = ((u32::MAX >> 1) >> bits) as usize;
    if core.lens.len() - 1 > max_code {
        emit_fwd(
            &core.edges[..m],
            &core.extra,
            &core.spelling,
            &core.inline16,
            &core.lens,
            n,
            mark,
            bits,
            out,
        );
        return (0, 0);
    }

    // Pick K_LANES uniform anchors matching emit_fwd_4lane_online so we never skip them.
    let mut anchors = [0u32; K_LANES];
    anchors[0] = mark;
    let step = (m / K_LANES).max(1);
    let mut count = 1usize;
    let mut cand = (mark as usize + step) % m;
    while count < K_LANES {
        if !anchors[..count].contains(&(cand as u32)) {
            anchors[count] = cand as u32;
            count += 1;
        }
        cand = (cand + step + 1) % m;
    }
    for &a in &anchors {
        core.edges[a as usize] |= TAG;
    }

    scratch.cache_key.fill(u64::MAX);
    let mask = (1u32 << bits) - 1;
    let code_mask = (u32::MAX >> 1) >> bits;
    let base_dict = core.lens.len();
    let mut contracted = 0u64;

    // One linear scan over `0..m`: contract `u -> b -> c` when `b` is untagged and inline-short.
    for u in 0..m {
        let eu = core.edges[u];
        let tag_u = eu & TAG;
        let b = (eu & mask) as usize;
        if b == u {
            continue;
        }
        let eb = core.edges[b];
        if (eb as i32) < 0 {
            // `b` is a tagged anchor: never skip over it.
            continue;
        }
        let ca = ((eu >> bits) & code_mask) as usize;
        let la = core.lens[ca];
        if la == LONG || la >= max_merged_len {
            continue;
        }
        let cb = ((eb >> bits) & code_mask) as usize;
        let lb = core.lens[cb];
        if lb == LONG || la + lb > max_merged_len {
            continue;
        }
        let c = (eb & mask) as usize;
        if c == u || c == b {
            continue;
        }
        // Look up `(ca, cb)` in 4096-entry direct-mapped L1d cache.
        let key = ((ca as u64) << 32) | (cb as u64);
        let slot = ((ca.wrapping_mul(0x9E37_79B9) ^ cb.wrapping_mul(0x85EB_CA6B)) >> 20) & 4095;
        let merged_code = if scratch.cache_key[slot] == key {
            scratch.cache_val[slot]
        } else if core.lens.len() <= max_code {
            let new_code = core.lens.len() as u32;
            let mut buf = [0u8; INLINE];
            let lau = usize::from(la);
            let lbu = usize::from(lb);
            buf[..lau].copy_from_slice(&core.inline16[ca][..lau]);
            buf[lau..lau + lbu].copy_from_slice(&core.inline16[cb][..lbu]);
            core.inline16.push(buf);
            core.lens.push(la + lb);
            scratch.cache_key[slot] = key;
            scratch.cache_val[slot] = new_code;
            new_code
        } else {
            continue;
        };
        core.edges[u] = tag_u | (merged_code << bits) | (c as u32);
        contracted += 1;
    }

    for &a in &anchors {
        core.edges[a as usize] &= !TAG;
    }

    let new_words = (core.lens.len() - base_dict) as u64;
    // Walk using exact safe 4-lane emission with our pre-verified anchors (falls back to 1-lane on multi-cycle/periodic).
    emit_unified_4lane(
        &mut core.edges[..m],
        &core.extra,
        &core.spelling,
        &core.inline16,
        &core.lens,
        &anchors_pool_for_2hop(&anchors),
        n,
        m,
        mark,
        bits,
        &mut core.lane_bufs,
        out,
    );
    (contracted, new_words)
}

fn anchors_pool_for_2hop(anchors: &[u32; K_LANES]) -> [u32; K_LANES * 4] {
    let mut pool = [0u32; K_LANES * 4];
    for (i, &a) in anchors.iter().enumerate() {
        pool[i * 4] = a;
        pool[i * 4 + 1] = a;
        pool[i * 4 + 2] = a;
        pool[i * 4 + 3] = a;
    }
    pool
}
