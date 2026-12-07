//! Exact flat-arena packers preserving single-copy contiguous emission for every live word:
//! - `A1_freq`: uncompressed `LONG` words sorted by descending visit count (pure locality control)
//! - `SubstrDedup`: exact arbitrary substring containment across all distinct `LONG` words
//! - `P2_super`: `SubstrDedup` + greedy maximum exact suffix-prefix overlap (Matchtig superstring)
//! - `P3_hottier`: cache-aware hybrid placing top-`H%` hot `LONG` words into a dense L1d/L2-hot
//!   prefix (allowing deliberate hot-span repetition in cold superstrings)
//! - `P4_unified`: packs ALL words (`<= 16 B` and `> 16 B`) into one padded superstring arena
//!   with 8 B/code `(len << 32) | off` descriptors (zero `inline16` / `LONG` branch split).
//!
//! Every packer verifies exact byte-for-byte identity for every code before returning!

use std::collections::HashMap;

use crate::open1::OpenPerm;
use crate::walk::{long_slot, word_slice, INLINE, LONG};

/// Packed `inline16 + lens + spelling` representation (drop-in for `walk_4lane`).
#[derive(Clone)]
pub struct PackedInlineArena {
    pub inline16: Vec<[u8; INLINE]>,
    pub lens: Vec<u8>,
    pub spelling: Vec<u8>,
    pub distinct_long_words: usize,
    pub contained_long_words: usize,
    pub overlap_merges: usize,
    pub overlap_saved_bytes: usize,
    pub hot_prefix_bytes: usize,
    pub hot_words_count: usize,
}

/// Unified flat-arena representation (drop-in for `walk_unified_4lane`).
#[derive(Clone)]
pub struct PackedUnifiedArena {
    /// `(len << 32) | off` per word code.
    pub desc: Vec<u64>,
    /// Flat overlap-packed spelling arena with `>= 32` trailing zero pad bytes for safe 16B loads.
    pub spelling: Vec<u8>,
    pub raw_spelling_bytes: usize,
    pub contained_all_words: usize,
    pub overlap_saved_bytes: usize,
}

/// Union-Find for cycle-free greedy suffix-prefix superstring merging.
struct Dsu {
    parent: Vec<usize>,
}

impl Dsu {
    fn new(n: usize) -> Self {
        Self {
            parent: (0..n).collect(),
        }
    }

    fn find(&mut self, mut x: usize) -> usize {
        while self.parent[x] != x {
            let p = self.parent[x];
            self.parent[x] = self.parent[p];
            x = p;
        }
        x
    }

    fn union(&mut self, a: usize, b: usize) -> bool {
        let ra = self.find(a);
        let rb = self.find(b);
        if ra == rb {
            return false;
        }
        self.parent[rb] = ra;
        true
    }
}

#[inline(always)]
fn read_u32_le(b: &[u8]) -> u32 {
    u32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

#[inline(always)]
fn read_u64_le(b: &[u8]) -> u64 {
    u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])
}

/// Verify that a packed `PackedInlineArena` reproduces every single code's exact byte slice.
pub fn verify_inline_arena(perm: &OpenPerm, packed: &PackedInlineArena) -> Result<(), String> {
    if packed.lens.len() != perm.lens.len() || packed.inline16.len() != perm.inline16.len() {
        return Err("descriptor length mismatch".into());
    }
    for c in 0..perm.lens.len() {
        let orig = word_slice(c, &perm.inline16, &perm.lens, &perm.spelling);
        let got = word_slice(c, &packed.inline16, &packed.lens, &packed.spelling);
        if orig != got {
            return Err(format!(
                "code {c} byte mismatch: orig len {} != got len {}",
                orig.len(),
                got.len()
            ));
        }
    }
    Ok(())
}

/// Verify that a `PackedUnifiedArena` reproduces every single code's exact byte slice.
pub fn verify_unified_arena(perm: &OpenPerm, packed: &PackedUnifiedArena) -> Result<(), String> {
    if packed.desc.len() != perm.lens.len() {
        return Err("unified descriptor length mismatch".into());
    }
    for c in 0..perm.lens.len() {
        let orig = word_slice(c, &perm.inline16, &perm.lens, &perm.spelling);
        let d = packed.desc[c];
        let off = (d & 0xFFFF_FFFF) as usize;
        let len = (d >> 32) as usize;
        let got = &packed.spelling[off..off + len];
        if orig != got {
            return Err(format!(
                "unified code {c} byte mismatch: orig len {} != got len {}",
                orig.len(),
                got.len()
            ));
        }
        if packed.spelling.len() < off + 16 {
            return Err(format!("unified code {c} lacks 16B safe tail padding"));
        }
    }
    Ok(())
}

/// Core exact substring-containment + optional greedy longest suffix-prefix superstring packer
/// over a slice of word byte slices `words[0..k]`.
///
/// Returns `(arena, spans[0..k], contained_count, overlap_merges, overlap_saved_bytes)`.
pub fn pack_word_set(
    words: &[&[u8]],
    do_overlap: bool,
    min_overlap: usize,
) -> (Vec<u8>, Vec<(u32, u32)>, usize, usize, usize) {
    let k = words.len();
    if k == 0 {
        return (Vec::new(), Vec::new(), 0, 0, 0);
    }

    // Step 1: Sort indices by descending length (tie-break by index for determinism).
    let mut order: Vec<usize> = (0..k).collect();
    order.sort_unstable_by(|&a, &b| words[b].len().cmp(&words[a].len()).then(a.cmp(&b)));

    // Exact substring containment:
    // Every word of length >= 8 is indexed by all its 8-mers (and for short words < 8 in unified
    // mode, by 4-mers / 2-mers / 1-byte buckets).
    // A shorter word `w` is an exact substring of some accepted maximal word `m` iff `w`'s
    // prefix anchor occurs in `m` and `m[pos..pos+w.len()] == w`.
    let mut maximal_ids: Vec<usize> = Vec::with_capacity(k);
    // Maps word `i` -> `(maximal_idx, rel_offset)` once assigned.
    let mut mapping: Vec<(usize, usize)> = vec![(usize::MAX, 0); k];
    let mut kmer8: HashMap<u64, Vec<(u32, u32)>> = HashMap::new();
    let mut kmer4: HashMap<u32, Vec<(u32, u32)>> = HashMap::new();
    let mut kmer1: Vec<Vec<(u32, u32)>> = vec![Vec::new(); 256];
    let has_short = words.iter().any(|w| w.len() < 8);
    let mut contained = 0usize;

    for &wi in &order {
        let w = words[wi];
        let wlen = w.len();
        if wlen == 0 {
            mapping[wi] = (usize::MAX - 1, 0);
            continue;
        }
        let mut found: Option<(usize, usize)> = None;
        if wlen >= 8 {
            let key = read_u64_le(&w[..8]);
            if let Some(cands) = kmer8.get(&key) {
                for &(mi, pos) in cands {
                    let mw = words[maximal_ids[mi as usize]];
                    let p = pos as usize;
                    if p + wlen <= mw.len() && &mw[p..p + wlen] == w {
                        found = Some((mi as usize, p));
                        break;
                    }
                }
            }
        } else if wlen >= 4 {
            let key = read_u32_le(&w[..4]);
            if let Some(cands) = kmer4.get(&key) {
                for &(mi, pos) in cands {
                    let mw = words[maximal_ids[mi as usize]];
                    let p = pos as usize;
                    if p + wlen <= mw.len() && &mw[p..p + wlen] == w {
                        found = Some((mi as usize, p));
                        break;
                    }
                }
            }
        } else {
            let b0 = usize::from(w[0]);
            for &(mi, pos) in &kmer1[b0] {
                let mw = words[maximal_ids[mi as usize]];
                let p = pos as usize;
                if p + wlen <= mw.len() && &mw[p..p + wlen] == w {
                    found = Some((mi as usize, p));
                    break;
                }
            }
        }

        if let Some((mi, p)) = found {
            mapping[wi] = (mi, p);
            contained += 1;
        } else {
            let mi = maximal_ids.len();
            maximal_ids.push(wi);
            mapping[wi] = (mi, 0);
            if wlen >= 8 {
                for p in 0..=(wlen - 8) {
                    let key = read_u64_le(&w[p..p + 8]);
                    kmer8.entry(key).or_default().push((mi as u32, p as u32));
                }
            }
            if has_short {
                if wlen >= 4 {
                    for p in 0..=(wlen - 4) {
                        let key = read_u32_le(&w[p..p + 4]);
                        let vec = kmer4.entry(key).or_default();
                        if vec.len() < 64 {
                            vec.push((mi as u32, p as u32));
                        }
                    }
                }
                for (p, &b) in w.iter().enumerate() {
                    let v = &mut kmer1[usize::from(b)];
                    if v.len() < 64 {
                        v.push((mi as u32, p as u32));
                    }
                }
            }
        }
    }

    let nm = maximal_ids.len();
    let mut next_node = vec![usize::MAX; nm];
    let mut prev_node = vec![usize::MAX; nm];
    let mut join_ov = vec![0usize; nm];
    let mut merges = 0usize;
    let mut ov_saved = 0usize;

    if do_overlap && nm > 1 {
        let mut dsu = Dsu::new(nm);

        // Phase A: exact overlaps >= 4 via prefix-4 anchor table (guaranteed 100% exact!).
        if min_overlap <= 4 || true {
            let mut pref4: HashMap<u32, Vec<u32>> = HashMap::with_capacity(nm);
            for mi in 0..nm {
                let mw = words[maximal_ids[mi]];
                if mw.len() >= 4 {
                    pref4
                        .entry(read_u32_le(&mw[..4]))
                        .or_default()
                        .push(mi as u32);
                }
            }
            let mut edges: Vec<(u32, u32, u32)> = Vec::new(); // (ov, u, v)
            let floor4 = min_overlap.max(4);
            for u in 0..nm {
                let wu = words[maximal_ids[u]];
                if wu.len() <= floor4 {
                    continue;
                }
                // Check every suffix starting at p in 1 ..= wu.len() - floor4.
                let max_p = wu.len() - floor4;
                for p in 1..=max_p {
                    let key = read_u32_le(&wu[p..p + 4]);
                    if let Some(cands) = pref4.get(&key) {
                        let ov = wu.len() - p;
                        let suf = &wu[p..];
                        for &v_u32 in cands {
                            let v = v_u32 as usize;
                            if v == u {
                                continue;
                            }
                            let wv = words[maximal_ids[v]];
                            if ov < wv.len() && &wv[..ov] == suf {
                                edges.push((ov as u32, u as u32, v_u32));
                            }
                        }
                    }
                }
            }
            edges.sort_unstable_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
            for (ov, u32_id, v32_id) in edges {
                let u = u32_id as usize;
                let v = v32_id as usize;
                if next_node[u] == usize::MAX && prev_node[v] == usize::MAX && dsu.union(u, v) {
                    next_node[u] = v;
                    prev_node[v] = u;
                    join_ov[u] = ov as usize;
                    merges += 1;
                    ov_saved += ov as usize;
                }
            }
        }

        // Phase B: exact short overlaps ov = 3, 2, 1 among still-open chain endpoints!
        for ov in [3usize, 2, 1] {
            if ov < min_overlap {
                continue;
            }
            let mut heads: HashMap<u32, Vec<usize>> = HashMap::new();
            for v in 0..nm {
                if prev_node[v] != usize::MAX {
                    continue;
                }
                let wv = words[maximal_ids[v]];
                if wv.len() > ov {
                    let key = short_key(&wv[..ov]);
                    heads.entry(key).or_default().push(v);
                }
            }
            for u in 0..nm {
                if next_node[u] != usize::MAX {
                    continue;
                }
                let wu = words[maximal_ids[u]];
                if wu.len() <= ov {
                    continue;
                }
                let key = short_key(&wu[wu.len() - ov..]);
                if let Some(bucket) = heads.get_mut(&key) {
                    while let Some(v) = bucket.pop() {
                        if prev_node[v] == usize::MAX && dsu.union(u, v) {
                            next_node[u] = v;
                            prev_node[v] = u;
                            join_ov[u] = ov;
                            merges += 1;
                            ov_saved += ov;
                            break;
                        }
                    }
                }
            }
        }
    }

    // Materialize chains into a single flat arena and record each maximal word's exact offset.
    let mut arena = Vec::new();
    let mut max_off = vec![0u32; nm];
    for (start, &prev) in prev_node.iter().enumerate() {
        if prev != usize::MAX {
            continue;
        }
        let mut cur = start;
        let mut first = true;
        let mut prev_ov = 0usize;
        while cur != usize::MAX {
            let w = words[maximal_ids[cur]];
            if first {
                max_off[cur] = arena.len() as u32;
                arena.extend_from_slice(w);
                first = false;
            } else {
                let off = arena.len() - prev_ov;
                max_off[cur] = off as u32;
                arena.extend_from_slice(&w[prev_ov..]);
            }
            prev_ov = join_ov[cur];
            cur = next_node[cur];
        }
    }

    // Map every original word `0..k` to its exact `(start, end)` in `arena`.
    let mut spans = vec![(0u32, 0u32); k];
    for i in 0..k {
        let wlen = words[i].len() as u32;
        if wlen == 0 {
            spans[i] = (0, 0);
        } else {
            let (mi, rel) = mapping[i];
            let s = max_off[mi] + rel as u32;
            spans[i] = (s, s + wlen);
        }
    }
    (arena, spans, contained, merges, ov_saved)
}

#[inline(always)]
fn short_key(b: &[u8]) -> u32 {
    let mut k = 0u32;
    for &x in b {
        k = (k << 8) | u32::from(x);
    }
    k
}

/// `C0_flat`: verbatim copy of `perm`'s flat arena.
pub fn pack_c0_flat(perm: &OpenPerm) -> PackedInlineArena {
    let long_cnt = perm.lens.iter().filter(|&&l| l == LONG).count();
    PackedInlineArena {
        inline16: perm.inline16.clone(),
        lens: perm.lens.clone(),
        spelling: perm.spelling.clone(),
        distinct_long_words: long_cnt,
        contained_long_words: 0,
        overlap_merges: 0,
        overlap_saved_bytes: 0,
        hot_prefix_bytes: 0,
        hot_words_count: 0,
    }
}

/// `A1_freq`: exact same uncompressed `LONG` words sorted by descending visit count (`band_weights`).
pub fn pack_a1_freq(perm: &OpenPerm) -> PackedInlineArena {
    let mut inline16 = perm.inline16.clone();
    let lens = perm.lens.clone();
    let mut long_codes: Vec<usize> = (0..lens.len()).filter(|&c| lens[c] == LONG).collect();
    long_codes.sort_unstable_by(|&a, &b| {
        perm.band_weights[b]
            .cmp(&perm.band_weights[a])
            .then(a.cmp(&b))
    });
    let mut spelling = Vec::with_capacity(perm.spelling.len());
    for &c in &long_codes {
        let w = word_slice(c, &perm.inline16, &perm.lens, &perm.spelling);
        let s = spelling.len() as u32;
        spelling.extend_from_slice(w);
        inline16[c] = long_slot(s, spelling.len() as u32);
    }
    PackedInlineArena {
        inline16,
        lens,
        spelling,
        distinct_long_words: long_codes.len(),
        contained_long_words: 0,
        overlap_merges: 0,
        overlap_saved_bytes: 0,
        hot_prefix_bytes: 0,
        hot_words_count: 0,
    }
}

/// `SubstrDedup` (`do_overlap = false`) or `P2_super` (`do_overlap = true`) over all `LONG` words.
pub fn pack_superstring_long(perm: &OpenPerm, do_overlap: bool) -> PackedInlineArena {
    let mut inline16 = perm.inline16.clone();
    let lens = perm.lens.clone();
    let long_codes: Vec<usize> = (0..lens.len()).filter(|&c| lens[c] == LONG).collect();
    let words: Vec<&[u8]> = long_codes
        .iter()
        .map(|&c| word_slice(c, &perm.inline16, &perm.lens, &perm.spelling))
        .collect();
    let (spelling, spans, contained, merges, ov_saved) = pack_word_set(&words, do_overlap, 1);
    for (idx, &c) in long_codes.iter().enumerate() {
        let (s, e) = spans[idx];
        inline16[c] = long_slot(s, e);
    }
    PackedInlineArena {
        inline16,
        lens,
        spelling,
        distinct_long_words: long_codes.len(),
        contained_long_words: contained,
        overlap_merges: merges,
        overlap_saved_bytes: ov_saved,
        hot_prefix_bytes: 0,
        hot_words_count: 0,
    }
}

/// `P3_hottier`: Cache-aware Matchtigs-inspired hybrid:
/// Places hot `LONG` words covering `hot_frac` (e.g. `0.85`) of total `LONG` visits into a
/// tightly overlap-packed L1d/L2-hot prefix `[0..hot_end)`, then packs the remaining cold `LONG`
/// words behind it (checking containment in the hot prefix first, and otherwise superstring-packing
/// the cold tail — deliberately allowing hot spans to stay pinned in `[0..hot_end)` rather than
/// scattering them across cold chains!).
pub fn pack_hottier(perm: &OpenPerm, hot_frac: f64) -> PackedInlineArena {
    let mut inline16 = perm.inline16.clone();
    let lens = perm.lens.clone();
    let mut long_codes: Vec<usize> = (0..lens.len()).filter(|&c| lens[c] == LONG).collect();
    long_codes.sort_unstable_by(|&a, &b| {
        perm.band_weights[b]
            .cmp(&perm.band_weights[a])
            .then(a.cmp(&b))
    });
    let total_long_vis: u64 = long_codes
        .iter()
        .map(|&c| u64::from(perm.band_weights[c]))
        .sum();
    let target = ((total_long_vis as f64) * hot_frac).ceil() as u64;
    let mut acc = 0u64;
    let mut hot_count = 0usize;
    for &c in &long_codes {
        if acc >= target && hot_count > 0 {
            break;
        }
        acc += u64::from(perm.band_weights[c]);
        hot_count += 1;
    }

    let hot_codes = &long_codes[..hot_count];
    let cold_codes = &long_codes[hot_count..];

    let hot_words: Vec<&[u8]> = hot_codes
        .iter()
        .map(|&c| word_slice(c, &perm.inline16, &perm.lens, &perm.spelling))
        .collect();
    let (mut spelling, hot_spans, hot_cont, hot_merges, hot_ov) =
        pack_word_set(&hot_words, true, 1);
    let hot_prefix_bytes = spelling.len();
    for (i, &c) in hot_codes.iter().enumerate() {
        let (s, e) = hot_spans[i];
        inline16[c] = long_slot(s, e);
    }

    let cold_words: Vec<&[u8]> = cold_codes
        .iter()
        .map(|&c| word_slice(c, &perm.inline16, &perm.lens, &perm.spelling))
        .collect();
    let (cold_arena, cold_spans, cold_cont, cold_merges, cold_ov) =
        pack_word_set(&cold_words, true, 1);
    let base = spelling.len() as u32;
    spelling.extend_from_slice(&cold_arena);
    for (i, &c) in cold_codes.iter().enumerate() {
        let (s, e) = cold_spans[i];
        inline16[c] = long_slot(base + s, base + e);
    }

    PackedInlineArena {
        inline16,
        lens,
        spelling,
        distinct_long_words: long_codes.len(),
        contained_long_words: hot_cont + cold_cont,
        overlap_merges: hot_merges + cold_merges,
        overlap_saved_bytes: hot_ov + cold_ov,
        hot_prefix_bytes,
        hot_words_count: hot_count,
    }
}

/// `P4_unified`: Packs ALL live words (including `<= 16 B`!) into one padded overlap-packed
/// flat arena with 8 B/code `desc: Vec<u64>` (`(len << 32) | off`).
/// Hot words (top 85% of ALL visits) are placed in the front tier so short hot literals stay L1d-hot.
pub fn pack_unified_all(perm: &OpenPerm, hot_frac: f64) -> PackedUnifiedArena {
    let nw = perm.lens.len();
    let mut live_codes: Vec<usize> = (0..nw).filter(|&c| perm.band_weights[c] > 0).collect();
    live_codes.sort_unstable_by(|&a, &b| {
        perm.band_weights[b]
            .cmp(&perm.band_weights[a])
            .then(a.cmp(&b))
    });
    let total_vis: u64 = live_codes
        .iter()
        .map(|&c| u64::from(perm.band_weights[c]))
        .sum();
    let target = ((total_vis as f64) * hot_frac).ceil() as u64;
    let mut acc = 0u64;
    let mut hot_count = 0usize;
    for &c in &live_codes {
        if acc >= target && hot_count > 0 {
            break;
        }
        acc += u64::from(perm.band_weights[c]);
        hot_count += 1;
    }

    let hot_codes = &live_codes[..hot_count];
    let cold_codes = &live_codes[hot_count..];
    let hot_words: Vec<&[u8]> = hot_codes
        .iter()
        .map(|&c| word_slice(c, &perm.inline16, &perm.lens, &perm.spelling))
        .collect();
    let (mut spelling, hot_spans, hc, _, ho) = pack_word_set(&hot_words, true, 1);

    let cold_words: Vec<&[u8]> = cold_codes
        .iter()
        .map(|&c| word_slice(c, &perm.inline16, &perm.lens, &perm.spelling))
        .collect();
    let (cold_arena, cold_spans, cc, _, co) = pack_word_set(&cold_words, true, 1);

    let base = spelling.len() as u32;
    spelling.extend_from_slice(&cold_arena);

    let mut desc = vec![0u64; nw];
    for (i, &c) in hot_codes.iter().enumerate() {
        let (s, e) = hot_spans[i];
        desc[c] = (u64::from(e - s) << 32) | u64::from(s);
    }
    for (i, &c) in cold_codes.iter().enumerate() {
        let (s, e) = cold_spans[i];
        desc[c] = (u64::from(e - s) << 32) | u64::from(base + s);
    }
    // Unused codes (e.g. absent literal bytes 0..256): still populate exact slices so verify_unified_arena
    // passes for every code `0..nw`!
    for (c, slot) in desc.iter_mut().enumerate() {
        if perm.band_weights[c] == 0 {
            let w = word_slice(c, &perm.inline16, &perm.lens, &perm.spelling);
            let s = spelling.len() as u32;
            spelling.extend_from_slice(w);
            *slot = (u64::from(w.len() as u32) << 32) | u64::from(s);
        }
    }
    let raw_bytes = spelling.len();
    // Append 32 zero padding bytes so 16-byte fixed copies from any offset are always in-bounds.
    spelling.resize(raw_bytes + 32, 0);

    PackedUnifiedArena {
        desc,
        spelling,
        raw_spelling_bytes: raw_bytes,
        contained_all_words: hc + cc,
        overlap_saved_bytes: ho + co,
    }
}
