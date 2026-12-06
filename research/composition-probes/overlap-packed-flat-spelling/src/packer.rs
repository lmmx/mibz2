#![forbid(unsafe_code)]

//! Exact overlap-packed flat spelling arenas (`S0`–`S4`) for variable-length return-word
//! dictionaries.
//!
//! Every mode produces a contiguous byte arena `spelling` and an exact `(offset, len)` span
//! for every input word `i in 0..words.len()`, preserving 100% single-copy contiguous emission:
//!   `&arena.spelling[off..off + len] == words[i]`.
//!
//! **Exactness invariant:** hash indices are strictly candidate filters; every containment
//! alias and every suffix-prefix overlap merge checks exact byte-slice equality before
//! accepting a span.

use std::collections::HashMap;

/// Exact packed flat spelling arena.
#[derive(Clone, Debug)]
pub struct PackedArena {
    /// Contiguous packed payload bytes (plus `pad_tail` zero bytes at the end).
    pub spelling: Vec<u8>,
    /// Exact `(start, len)` span in `spelling` for each input word `0..words.len()`.
    pub spans: Vec<(u32, u32)>,
    /// Structural accounting (excludes tail padding in `payload_bytes`, includes it in `total_bytes`).
    pub stats: PackStats,
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, Default)]
pub struct PackStats {
    pub num_words: usize,
    pub unpacked_bytes: usize,
    pub payload_bytes: usize,
    pub total_bytes: usize,
    pub contained_words: usize,
    pub contained_bytes: usize,
    pub overlap_merges: usize,
    pub overlap_saved_bytes: usize,
    pub hot_words: usize,
    pub hot_payload_bytes: usize,
    pub hot_dup_bytes: usize,
}

/// Verify that every word's `(start, len)` slice matches `words[i]` byte-for-byte.
pub fn verify_packed_arena(arena: &PackedArena, words: &[&[u8]], pad_tail: usize) {
    assert_eq!(arena.spans.len(), words.len(), "span count mismatch");
    assert!(
        arena.spelling.len() >= arena.stats.payload_bytes + pad_tail,
        "missing tail padding"
    );
    for (i, (&w, &(start, len))) in words.iter().zip(arena.spans.iter()).enumerate() {
        let s = start as usize;
        let l = len as usize;
        assert_eq!(l, w.len(), "word {i} len mismatch");
        assert!(s + l <= arena.spelling.len(), "word {i} out of bounds");
        assert_eq!(&arena.spelling[s..s + l], w, "word {i} byte mismatch");
    }
}

/// `S0_unpacked`: verbatim concatenation in input order (zero containment, zero overlap).
pub fn pack_unpacked(words: &[&[u8]], pad_tail: usize) -> PackedArena {
    let unpacked_bytes: usize = words.iter().map(|w| w.len()).sum();
    let mut spelling = Vec::with_capacity(unpacked_bytes + pad_tail);
    let mut spans = Vec::with_capacity(words.len());
    for &w in words {
        let start = spelling.len() as u32;
        spelling.extend_from_slice(w);
        spans.push((start, w.len() as u32));
    }
    let payload_bytes = spelling.len();
    spelling.resize(payload_bytes + pad_tail, 0);
    let stats = PackStats {
        num_words: words.len(),
        unpacked_bytes,
        payload_bytes,
        total_bytes: spelling.len(),
        ..PackStats::default()
    };
    PackedArena {
        spelling,
        spans,
        stats,
    }
}

/// `S4_hot_only`: pure frequency-sorted unpacked arena (zero containment, zero overlap).
/// Causal locality control separating hot-word clustering from overlap byte compaction.
pub fn pack_hot_only(words: &[&[u8]], freqs: &[u64], pad_tail: usize) -> PackedArena {
    assert_eq!(words.len(), freqs.len());
    let unpacked_bytes: usize = words.iter().map(|w| w.len()).sum();
    let mut order: Vec<usize> = (0..words.len()).collect();
    order.sort_by(|&a, &b| {
        freqs[b]
            .cmp(&freqs[a])
            .then_with(|| words[a].len().cmp(&words[b].len()))
            .then_with(|| a.cmp(&b))
    });
    let mut spelling = Vec::with_capacity(unpacked_bytes + pad_tail);
    let mut spans = vec![(0u32, 0u32); words.len()];
    for idx in order {
        let w = words[idx];
        let start = spelling.len() as u32;
        spelling.extend_from_slice(w);
        spans[idx] = (start, w.len() as u32);
    }
    let payload_bytes = spelling.len();
    spelling.resize(payload_bytes + pad_tail, 0);
    let stats = PackStats {
        num_words: words.len(),
        unpacked_bytes,
        payload_bytes,
        total_bytes: spelling.len(),
        ..PackStats::default()
    };
    PackedArena {
        spelling,
        spans,
        stats,
    }
}

/// Fast exact substring-containment index over an append-only byte buffer.
///
/// Uses flat linked lists keyed by:
/// - `pos1`: direct `[u32; 256]` for 1-byte words;
/// - `pos2`: direct `[u32; 65536]` for 2-byte words;
/// - `h4`: 18-bit hash table (`262_144` buckets) over 4-byte windows for `len >= 4`
///   (and `h3` 16-bit table for `len == 3`);
/// - `h8`: 18-bit hash table (`262_144` buckets) over 8-byte windows for `len >= 8`.
///
/// For any query `w`, probes the *rarest* anchor window (choosing among start/mid/end
/// windows so repeated-byte runs like `"        "` never trigger quadratic scans) and
/// verifies exact byte-slice equality `&arena[cand..cand + w.len()] == w`.
struct ExactSubstringIndex {
    pos1: [u32; 256],
    pos2: Vec<u32>,
    head3: Vec<u32>,
    cnt3: Vec<u32>,
    next3: Vec<u32>,
    head4: Vec<u32>,
    cnt4: Vec<u32>,
    next4: Vec<u32>,
    head8: Vec<u32>,
    cnt8: Vec<u32>,
    next8: Vec<u32>,
    indexed_len: usize,
}

const H3_BITS: usize = 16;
const H3_MASK: usize = (1 << H3_BITS) - 1;
const H4_BITS: usize = 18;
const H4_MASK: usize = (1 << H4_BITS) - 1;
const H8_BITS: usize = 18;
const H8_MASK: usize = (1 << H8_BITS) - 1;
const NONE: u32 = u32::MAX;
/// Maximum bucket chain walk before skipping a pathological uniform bucket (still exact; never false-positive).
const MAX_CHAIN_PROBE: usize = 256;

#[inline(always)]
fn hash3(b: &[u8]) -> usize {
    let v = u32::from(b[0]) | (u32::from(b[1]) << 8) | (u32::from(b[2]) << 16);
    ((v.wrapping_mul(0x9E37_79B1)) >> (32 - H3_BITS)) as usize & H3_MASK
}

#[inline(always)]
fn hash4(b: &[u8]) -> usize {
    let v = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    ((v.wrapping_mul(0x9E37_79B1)) >> (32 - H4_BITS)) as usize & H4_MASK
}

#[inline(always)]
fn hash8(b: &[u8]) -> usize {
    let v = u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]);
    ((v.wrapping_mul(0x9E37_79B9_7F4A_7C15)) >> (64 - H8_BITS)) as usize & H8_MASK
}

impl ExactSubstringIndex {
    fn new(cap_bytes: usize) -> Self {
        Self {
            pos1: [NONE; 256],
            pos2: vec![NONE; 65_536],
            head3: vec![NONE; 1 << H3_BITS],
            cnt3: vec![0; 1 << H3_BITS],
            next3: Vec::with_capacity(cap_bytes),
            head4: vec![NONE; 1 << H4_BITS],
            cnt4: vec![0; 1 << H4_BITS],
            next4: Vec::with_capacity(cap_bytes),
            head8: vec![NONE; 1 << H8_BITS],
            cnt8: vec![0; 1 << H8_BITS],
            next8: Vec::with_capacity(cap_bytes),
            indexed_len: 0,
        }
    }

    /// Index a newly appended segment `arena[seg_start..arena.len()]`.
    /// Only windows strictly inside the segment are indexed when `allow_cross` is false;
    /// when `allow_cross` is true (e.g. a contiguous superstring arena), boundary-crossing
    /// windows are also valid substrings of the arena.
    fn index_segment(&mut self, arena: &[u8], seg_start: usize, allow_cross: bool) {
        let n = arena.len();
        if n > self.next3.len() {
            self.next3.resize(n, NONE);
            self.next4.resize(n, NONE);
            self.next8.resize(n, NONE);
        }
        let s1 = seg_start;
        for (i, &b) in arena[s1..n].iter().enumerate() {
            let p = (s1 + i) as u32;
            if self.pos1[b as usize] == NONE {
                self.pos1[b as usize] = p;
            }
        }
        let s2 = if allow_cross {
            seg_start.saturating_sub(1)
        } else {
            seg_start
        };
        if n >= s2 + 2 {
            for p in s2..=n - 2 {
                let k = (usize::from(arena[p]) << 8) | usize::from(arena[p + 1]);
                if self.pos2[k] == NONE {
                    self.pos2[k] = p as u32;
                }
            }
        }
        let s3 = if allow_cross {
            seg_start.saturating_sub(2)
        } else {
            seg_start
        };
        if n >= s3 + 3 {
            for p in s3..=n - 3 {
                let h = hash3(&arena[p..p + 3]);
                self.next3[p] = self.head3[h];
                self.head3[h] = p as u32;
                self.cnt3[h] = self.cnt3[h].saturating_add(1);
            }
        }
        let s4 = if allow_cross {
            seg_start.saturating_sub(3)
        } else {
            seg_start
        };
        if n >= s4 + 4 {
            for p in s4..=n - 4 {
                let h = hash4(&arena[p..p + 4]);
                self.next4[p] = self.head4[h];
                self.head4[h] = p as u32;
                self.cnt4[h] = self.cnt4[h].saturating_add(1);
            }
        }
        let s8 = if allow_cross {
            seg_start.saturating_sub(7)
        } else {
            seg_start
        };
        if n >= s8 + 8 {
            for p in s8..=n - 8 {
                let h = hash8(&arena[p..p + 8]);
                self.next8[p] = self.head8[h];
                self.head8[h] = p as u32;
                self.cnt8[h] = self.cnt8[h].saturating_add(1);
            }
        }
        self.indexed_len = n;
    }

    /// Find an exact occurrence of `w` in `arena[..self.indexed_len]`.
    /// When `owner` is `Some(o)`, requires the entire match `[s..s+l)` to lie within a single
    /// host word (`o[s] == o[s + l - 1]`).
    fn find(&self, arena: &[u8], w: &[u8], owner: Option<&[u32]>) -> Option<u32> {
        let l = w.len();
        if l == 0 {
            return Some(0);
        }
        let same_owner = |s: usize| owner.is_none_or(|o| o[s] == o[s + l - 1]);
        if l == 1 {
            let p = self.pos1[w[0] as usize];
            return (p != NONE).then_some(p);
        }
        if l == 2 {
            let k = (usize::from(w[0]) << 8) | usize::from(w[1]);
            let p = self.pos2[k];
            if p != NONE && same_owner(p as usize) {
                return Some(p);
            }
            return None;
        }
        if l == 3 {
            let h = hash3(w);
            let mut cur = self.head3[h];
            let mut steps = 0usize;
            while cur != NONE && steps < MAX_CHAIN_PROBE {
                let p = cur as usize;
                if p + 3 <= self.indexed_len && same_owner(p) && &arena[p..p + 3] == w {
                    return Some(cur);
                }
                cur = self.next3[p];
                steps += 1;
            }
            return None;
        }
        if l < 8 {
            // Choose the rarer of the prefix 4-gram and suffix 4-gram.
            let h_lo = hash4(&w[..4]);
            let h_hi = hash4(&w[l - 4..]);
            let (anchor_off, h) = if self.cnt4[h_lo] <= self.cnt4[h_hi] {
                (0usize, h_lo)
            } else {
                (l - 4, h_hi)
            };
            let mut cur = self.head4[h];
            let mut steps = 0usize;
            while cur != NONE && steps < MAX_CHAIN_PROBE {
                let p = cur as usize;
                if p >= anchor_off {
                    let s = p - anchor_off;
                    if s + l <= self.indexed_len && same_owner(s) && &arena[s..s + l] == w {
                        return Some(s as u32);
                    }
                }
                cur = self.next4[p];
                steps += 1;
            }
            return None;
        }
        // `l >= 8`: choose the rarest 8-gram among up to 5 evenly-spaced positions in `w`.
        let mut best_off = 0usize;
        let mut best_h = hash8(&w[..8]);
        let mut best_cnt = self.cnt8[best_h];
        if best_cnt > 1 {
            let max_off = l - 8;
            let probes = [max_off, max_off / 2, max_off / 4, (max_off * 3) / 4];
            for off in probes {
                if off > 0 && off <= max_off {
                    let h = hash8(&w[off..off + 8]);
                    let c = self.cnt8[h];
                    if c < best_cnt {
                        best_cnt = c;
                        best_off = off;
                        best_h = h;
                        if c == 0 {
                            return None;
                        }
                    }
                }
            }
        }
        if best_cnt == 0 {
            return None;
        }
        let mut cur = self.head8[best_h];
        let mut steps = 0usize;
        while cur != NONE && steps < MAX_CHAIN_PROBE {
            let p = cur as usize;
            if p >= best_off {
                let s = p - best_off;
                if s + l <= self.indexed_len && same_owner(s) && &arena[s..s + l] == w {
                    return Some(s as u32);
                }
            }
            cur = self.next8[p];
            steps += 1;
        }
        None
    }
}

/// `S1_contain`: exact substring containment aliasing only (zero suffix-prefix chaining).
///
/// Sorts words by descending length; any word that is an exact substring of a previously
/// placed single host word aliases into that span at zero byte cost.
pub fn pack_containment(words: &[&[u8]], pad_tail: usize) -> PackedArena {
    let unpacked_bytes: usize = words.iter().map(|w| w.len()).sum();
    let mut order: Vec<usize> = (0..words.len()).collect();
    order.sort_by(|&a, &b| words[b].len().cmp(&words[a].len()).then_with(|| a.cmp(&b)));

    let mut spelling = Vec::with_capacity(unpacked_bytes + pad_tail);
    let mut word_owner = Vec::with_capacity(unpacked_bytes);
    let mut spans = vec![(0u32, 0u32); words.len()];
    let mut idx_search = ExactSubstringIndex::new(unpacked_bytes);
    let mut contained_words = 0usize;
    let mut contained_bytes = 0usize;
    let mut host_id = 0u32;

    for idx in order {
        let w = words[idx];
        if let Some(pos) = idx_search.find(&spelling, w, Some(&word_owner)) {
            spans[idx] = (pos, w.len() as u32);
            contained_words += 1;
            contained_bytes += w.len();
        } else {
            let start = spelling.len();
            spelling.extend_from_slice(w);
            word_owner.resize(spelling.len(), host_id);
            host_id += 1;
            idx_search.index_segment(&spelling, start, false);
            spans[idx] = (start as u32, w.len() as u32);
        }
    }
    let payload_bytes = spelling.len();
    spelling.resize(payload_bytes + pad_tail, 0);
    let stats = PackStats {
        num_words: words.len(),
        unpacked_bytes,
        payload_bytes,
        total_bytes: spelling.len(),
        contained_words,
        contained_bytes,
        ..PackStats::default()
    };
    PackedArena {
        spelling,
        spans,
        stats,
    }
}

/// Internal helper: given a subset of words `subset` (indices into `words`), first filter out
/// words contained inside already-placed `arena` (if `existing_idx` is `Some`), then eliminate
/// internal containment among `subset`, then greedily merge suffix-prefix overlaps (`>= min_ov`)
/// among maximal words, appending the resulting superstring chains to `arena`.
#[allow(clippy::too_many_arguments)]
fn pack_subset_greedy_into(
    words: &[&[u8]],
    subset: &[usize],
    min_ov: usize,
    arena: &mut Vec<u8>,
    existing_idx: Option<&ExactSubstringIndex>,
    spans: &mut [(u32, u32)],
    contained_words: &mut usize,
    contained_bytes: &mut usize,
    overlap_merges: &mut usize,
    overlap_saved_bytes: &mut usize,
) {
    if subset.is_empty() {
        return;
    }
    // 1. Sort descending by length so any containment strictly goes from longer -> shorter.
    let mut order: Vec<usize> = subset.to_vec();
    order.sort_by(|&a, &b| words[b].len().cmp(&words[a].len()).then_with(|| a.cmp(&b)));

    let subset_bytes: usize = order.iter().map(|&i| words[i].len()).sum();
    let mut temp_buf = Vec::with_capacity(subset_bytes);
    let mut local_idx = ExactSubstringIndex::new(subset_bytes);

    // Maximal words in `subset`: `(orig_word_idx, start_in_temp, len)`
    let mut maximal: Vec<(usize, usize, usize)> = Vec::with_capacity(order.len());
    // Map `temp_buf` offset -> maximal index (for recovering host maximal word of contained words).
    let mut temp_owner: Vec<u32> = Vec::with_capacity(subset_bytes);
    // Contained words inside `subset`: `(orig_word_idx, host_max_idx, rel_off)`
    let mut local_contained: Vec<(usize, usize, u32)> = Vec::new();

    for orig_idx in order {
        let w = words[orig_idx];
        // First check against already-placed prefix (e.g. hot core) if provided.
        if let Some(ex) = existing_idx {
            if let Some(pos) = ex.find(arena, w, None) {
                spans[orig_idx] = (pos, w.len() as u32);
                *contained_words += 1;
                *contained_bytes += w.len();
                continue;
            }
        }
        // Check against single maximal words in this subset (strictly within one host word).
        if let Some(pos) = local_idx.find(&temp_buf, w, Some(&temp_owner)) {
            let p = pos as usize;
            let host = temp_owner[p] as usize;
            let host_start = maximal[host].1;
            let rel = (p - host_start) as u32;
            local_contained.push((orig_idx, host, rel));
            *contained_words += 1;
            *contained_bytes += w.len();
            continue;
        }
        let m_id = maximal.len();
        let start = temp_buf.len();
        temp_buf.extend_from_slice(w);
        temp_owner.resize(temp_buf.len(), m_id as u32);
        local_idx.index_segment(&temp_buf, start, false);
        maximal.push((orig_idx, start, w.len()));
    }

    let k = maximal.len();
    if k == 0 {
        return;
    }

    // 2. Exact suffix-prefix overlap discovery among the `k` maximal words.
    // Index each maximal word `v` with `len >= min_ov` by its first `anchor_k` bytes
    // (`anchor_k = min_ov.min(4).max(1)`).
    let anchor_k = min_ov.clamp(1, 4);
    let mut prefix_map: HashMap<u32, Vec<u32>> = HashMap::with_capacity(k);
    let pack_anchor = |s: &[u8]| -> u32 {
        let mut v = 0u32;
        for (j, &b) in s[..anchor_k].iter().enumerate() {
            v |= u32::from(b) << (8 * j);
        }
        v
    };
    for (v_id, &(orig_v, _, len_v)) in maximal.iter().enumerate() {
        if len_v > min_ov {
            let key = pack_anchor(words[orig_v]);
            prefix_map.entry(key).or_default().push(v_id as u32);
        }
    }

    // For each maximal word `u`, find its top-4 distinct maximum-overlap successors `v != u`.
    // Keeping top-4 candidates per `u` avoids O(k^2) edge blowup while preserving greedy quality.
    let mut edges: Vec<(u32, u32, u32)> = Vec::with_capacity(k * 2);
    for (u_id, &(orig_u, _, len_u)) in maximal.iter().enumerate() {
        if len_u <= min_ov {
            continue;
        }
        let wu = words[orig_u];
        // Track best few `(ov, v_id)` for this `u`, scanning `pos` from 1 upwards (decreasing `ov`).
        let mut found = [(0u32, NONE); 4];
        let mut n_found = 0usize;
        let max_pos = len_u - min_ov;
        for pos in 1..=max_pos {
            let ov = len_u - pos;
            if n_found == 4 && (ov as u32) <= found[3].0 {
                break;
            }
            let key = pack_anchor(&wu[pos..]);
            let Some(bucket) = prefix_map.get(&key) else {
                continue;
            };
            // Bound pathological uniform buckets cleanly while staying 100% exact.
            let limit = bucket.len().min(64);
            let suf = &wu[pos..];
            for &v_u32 in &bucket[..limit] {
                let v_id = v_u32 as usize;
                if v_id == u_id {
                    continue;
                }
                let wv = words[maximal[v_id].0];
                if wv.len() <= ov {
                    continue;
                }
                if &wv[..ov] == suf {
                    // Deduplicate `v_id` (keep largest `ov` since `pos` increases).
                    if found[..n_found].iter().any(|&(_, prev_v)| prev_v == v_u32) {
                        continue;
                    }
                    let ov32 = ov as u32;
                    if n_found < 4 {
                        found[n_found] = (ov32, v_u32);
                        n_found += 1;
                    } else if ov32 > found[3].0 {
                        found[3] = (ov32, v_u32);
                    }
                    // Keep `found[..n_found]` sorted descending by `ov`.
                    let mut j = n_found - 1;
                    while j > 0 && found[j].0 > found[j - 1].0 {
                        found.swap(j, j - 1);
                        j -= 1;
                    }
                }
            }
        }
        for &(ov32, v_u32) in &found[..n_found] {
            edges.push((ov32, u_id as u32, v_u32));
        }
    }

    // 3. Greedy path-cover (maximum overlap first, cycle-free via path-endpoint tracking).
    edges.sort_unstable_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| a.1.cmp(&b.1))
            .then_with(|| a.2.cmp(&b.2))
    });

    let mut next_node = vec![NONE; k];
    let mut prev_node = vec![NONE; k];
    let mut next_ov = vec![0u32; k];
    let mut chain_head: Vec<u32> = (0..k as u32).collect();
    let mut chain_tail: Vec<u32> = (0..k as u32).collect();

    for (ov, u, v) in edges {
        let ui = u as usize;
        let vi = v as usize;
        if next_node[ui] != NONE || prev_node[vi] != NONE {
            continue;
        }
        // Prevent cycle: `u` is tail of its chain and `v` is head of its chain.
        let hu = chain_head[ui];
        if hu == v {
            continue;
        }
        let tv = chain_tail[vi];
        next_node[ui] = v;
        prev_node[vi] = u;
        next_ov[ui] = ov;
        chain_tail[hu as usize] = tv;
        chain_head[tv as usize] = hu;
        *overlap_merges += 1;
        *overlap_saved_bytes += ov as usize;
    }

    // 4. Emit every chain contiguously into `arena` and assign exact spans.
    let mut max_starts = vec![0u32; k];
    for start_id in 0..k {
        if prev_node[start_id] != NONE {
            continue;
        }
        let mut cur = start_id;
        let mut first = true;
        loop {
            let orig = maximal[cur].0;
            let w = words[orig];
            let pos = if first {
                let s = arena.len() as u32;
                arena.extend_from_slice(w);
                s
            } else {
                // Previous step left `ov` bytes already at the tail of `arena`.
                let p_idx = prev_node[cur] as usize;
                let ov = next_ov[p_idx] as usize;
                let s = (arena.len() - ov) as u32;
                debug_assert_eq!(&arena[s as usize..], &w[..ov]);
                arena.extend_from_slice(&w[ov..]);
                s
            };
            max_starts[cur] = pos;
            spans[orig] = (pos, w.len() as u32);
            first = false;
            let nxt = next_node[cur];
            if nxt == NONE {
                break;
            }
            cur = nxt as usize;
        }
    }

    // 5. Propagate exact spans to words contained inside a maximal word of this subset.
    for (orig_idx, host_max, rel) in local_contained {
        let pos = max_starts[host_max] + rel;
        spans[orig_idx] = (pos, words[orig_idx].len() as u32);
    }
}

/// `S2_matchtig_size`: exact containment + greedy maximum-overlap superstring minimizing bytes.
pub fn pack_matchtig_size(words: &[&[u8]], min_ov: usize, pad_tail: usize) -> PackedArena {
    let unpacked_bytes: usize = words.iter().map(|w| w.len()).sum();
    let subset: Vec<usize> = (0..words.len()).collect();
    let mut spelling = Vec::with_capacity(unpacked_bytes + pad_tail);
    let mut spans = vec![(0u32, 0u32); words.len()];
    let mut contained_words = 0usize;
    let mut contained_bytes = 0usize;
    let mut overlap_merges = 0usize;
    let mut overlap_saved_bytes = 0usize;

    pack_subset_greedy_into(
        words,
        &subset,
        min_ov,
        &mut spelling,
        None,
        &mut spans,
        &mut contained_words,
        &mut contained_bytes,
        &mut overlap_merges,
        &mut overlap_saved_bytes,
    );

    let payload_bytes = spelling.len();
    spelling.resize(payload_bytes + pad_tail, 0);
    let stats = PackStats {
        num_words: words.len(),
        unpacked_bytes,
        payload_bytes,
        total_bytes: spelling.len(),
        contained_words,
        contained_bytes,
        overlap_merges,
        overlap_saved_bytes,
        ..PackStats::default()
    };
    PackedArena {
        spelling,
        spans,
        stats,
    }
}

/// `S3_hot_cold_local`: Cache-aware hot-cold overlap superstring with deliberate hot isolation.
///
/// Partitions words by descending visit frequency into a **hot core** (smallest prefix covering
/// `>= hot_frac` of total visits) and a **cold tail**.
/// 1. Packs the hot core contiguously at offset 0 using `pack_subset_greedy_into` (deliberately
///    retaining hot words in the L1d/L2 prefix even if they are substrings of cold words).
/// 2. Indexes the hot prefix with `ExactSubstringIndex` (`allow_cross = true`) so cold words
///    contained anywhere inside the hot superstring alias into it for free.
/// 3. Packs remaining cold words with `pack_subset_greedy_into` into the tail.
pub fn pack_hot_cold_local(
    words: &[&[u8]],
    freqs: &[u64],
    hot_frac: f64,
    min_ov: usize,
    pad_tail: usize,
) -> PackedArena {
    assert_eq!(words.len(), freqs.len());
    let unpacked_bytes: usize = words.iter().map(|w| w.len()).sum();
    let total_visits: u64 = freqs.iter().sum();

    let mut by_freq: Vec<usize> = (0..words.len()).collect();
    by_freq.sort_by(|&a, &b| {
        freqs[b]
            .cmp(&freqs[a])
            .then_with(|| words[a].len().cmp(&words[b].len()))
            .then_with(|| a.cmp(&b))
    });

    let target_visits = ((total_visits as f64) * hot_frac).ceil() as u64;
    let mut cum = 0u64;
    let mut split = 0usize;
    for &idx in &by_freq {
        if freqs[idx] == 0 {
            break;
        }
        cum += freqs[idx];
        split += 1;
        if cum >= target_visits {
            break;
        }
    }
    let hot_subset = &by_freq[..split];
    let cold_subset = &by_freq[split..];

    let mut spelling = Vec::with_capacity(unpacked_bytes + pad_tail);
    let mut spans = vec![(0u32, 0u32); words.len()];
    let mut contained_words = 0usize;
    let mut contained_bytes = 0usize;
    let mut overlap_merges = 0usize;
    let mut overlap_saved_bytes = 0usize;

    // 1. Pack hot core first at offset 0.
    pack_subset_greedy_into(
        words,
        hot_subset,
        min_ov,
        &mut spelling,
        None,
        &mut spans,
        &mut contained_words,
        &mut contained_bytes,
        &mut overlap_merges,
        &mut overlap_saved_bytes,
    );
    let hot_payload_bytes = spelling.len();

    // 2. Index hot superstring (cross-boundary substrings valid!) and pack cold tail.
    let mut hot_index = ExactSubstringIndex::new(hot_payload_bytes);
    if hot_payload_bytes > 0 {
        hot_index.index_segment(&spelling, 0, true);
    }
    pack_subset_greedy_into(
        words,
        cold_subset,
        min_ov,
        &mut spelling,
        Some(&hot_index),
        &mut spans,
        &mut contained_words,
        &mut contained_bytes,
        &mut overlap_merges,
        &mut overlap_saved_bytes,
    );

    let payload_bytes = spelling.len();
    spelling.resize(payload_bytes + pad_tail, 0);
    let stats = PackStats {
        num_words: words.len(),
        unpacked_bytes,
        payload_bytes,
        total_bytes: spelling.len(),
        contained_words,
        contained_bytes,
        overlap_merges,
        overlap_saved_bytes,
        hot_words: hot_subset.len(),
        hot_payload_bytes,
        hot_dup_bytes: 0, // computed relative to S2 in caller if needed
    };
    PackedArena {
        spelling,
        spans,
        stats,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_overlap_and_containment_edge_cases() {
        let owned: Vec<Vec<u8>> = vec![
            b"".to_vec(),
            b"a".to_vec(),
            b"aa".to_vec(),
            b"aaa".to_vec(),
            b"aaaa".to_vec(),
            b"ABCDEF".to_vec(),
            b"DEFGHI".to_vec(),
            b"GHIJKL".to_vec(),
            b"EFGH".to_vec(),
            b"BCDEFGHIJK".to_vec(),
            b"0123456789abcdef0123456789".to_vec(),
            b"89abcdef0123456789XYZ".to_vec(),
            b"cdef012345".to_vec(),
            vec![b'Q'; 4100],
            vec![b'Q'; 17],
            b"\"wikibase-entityid\":{\"entity-type\":\"item\",\"numeric-id\":".to_vec(),
            b"\"entity-type\":\"item\"".to_vec(),
            b",\"numeric-id\":12345}".to_vec(),
        ];
        let words: Vec<&[u8]> = owned.iter().map(|v| v.as_slice()).collect();
        let freqs: Vec<u64> = (0..words.len())
            .map(|i| ((i * 7 + 3) % 19 + 1) as u64)
            .collect();

        for pad in [0usize, 32] {
            let a0 = pack_unpacked(&words, pad);
            verify_packed_arena(&a0, &words, pad);

            let a1 = pack_containment(&words, pad);
            verify_packed_arena(&a1, &words, pad);
            assert!(a1.stats.payload_bytes < a0.stats.payload_bytes);

            let a2 = pack_matchtig_size(&words, 3, pad);
            verify_packed_arena(&a2, &words, pad);
            assert!(a2.stats.payload_bytes < a1.stats.payload_bytes);

            let a3 = pack_hot_cold_local(&words, &freqs, 0.90, 3, pad);
            verify_packed_arena(&a3, &words, pad);
            assert!(a3.stats.payload_bytes < a0.stats.payload_bytes);

            let a4 = pack_hot_only(&words, &freqs, pad);
            verify_packed_arena(&a4, &words, pad);
            assert_eq!(a4.stats.payload_bytes, a0.stats.payload_bytes);
        }
    }

    #[test]
    fn exact_matchtig_overlap_chain_savings() {
        let w = [
            &b"ABCDEFGH"[..],
            &b"EFGHIJKL"[..],
            &b"IJKLMNOP"[..],
            &b"MNOPQRST"[..],
        ];
        let a2 = pack_matchtig_size(&w, 4, 0);
        verify_packed_arena(&a2, &w, 0);
        // 4 * 8 = 32 unpacked -> "ABCDEFGHIJKLMNOPQRST" = 20 bytes!
        assert_eq!(a2.stats.payload_bytes, 20);
        assert_eq!(a2.stats.overlap_merges, 3);
        assert_eq!(a2.stats.overlap_saved_bytes, 12);
    }

    #[test]
    fn cross_word_boundary_no_false_containment() {
        // `w2` straddles `w0 || w1` if concatenated in temp_buf, while `w1` chains with `w3`
        // so `w0` and `w1` are reordered apart in the final arena.
        let w = [
            &b"XXXXXXXX_tail1234"[..],
            &b"head5678_YYYYYYYY"[..],
            &b"tail1234head5678"[..],
            &b"YYYYYYYY_ZZZZZZZZ"[..],
            &b"WWWWWWWW_XXXXXXXX"[..],
        ];
        let freqs = [10u64, 5, 2, 1, 1];
        for pad in [0usize, 32] {
            let a1 = pack_containment(&w, pad);
            verify_packed_arena(&a1, &w, pad);
            let a2 = pack_matchtig_size(&w, 4, pad);
            verify_packed_arena(&a2, &w, pad);
            let a3 = pack_hot_cold_local(&w, &freqs, 0.80, 4, pad);
            verify_packed_arena(&a3, &w, pad);
        }
    }
}
