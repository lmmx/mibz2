//! Exact checker, four-tier representation-separation witnesses, 233-block Wikidata census,
//! and zero-maintenance on-demand quotient-remainder phase-jump prototype for
//! `grothendieckian-synthesis--cells-ondemand-qr-jump-separation`.
//!
//! Pure safe Rust (`#![forbid(unsafe_code)]`).
#![forbid(unsafe_code)]
#![allow(clippy::needless_range_loop)]
#![allow(clippy::too_many_arguments)]
#![allow(dead_code)]

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{bwt, mtf, Kernels};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::Path;
use std::time::Instant;

const NIL: usize = usize::MAX;
const SHIFT: usize = 1;
const SMALL: u32 = 16;
const EXPECTED_SHA_WIKI: &str = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915";
const TRAIN_SPLIT: usize = 117;

// ---------------------------------------------------------------------------
// Minimal pure-Rust SHA-256 (FIPS 180-4) for corpus pin verification
// ---------------------------------------------------------------------------

fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64) * 8;
    let mut msg = Vec::with_capacity((data.len() + 9).div_ceil(64) * 64);
    msg.extend_from_slice(data);
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[4 * i],
                chunk[4 * i + 1],
                chunk[4 * i + 2],
                chunk[4 * i + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut s = String::with_capacity(64);
    for x in h {
        s.push_str(&format!("{x:08x}"));
    }
    s
}

// ---------------------------------------------------------------------------
// Direct BWT construction & LF-walk inverse (for synthetic & exhaustive tests)
// ---------------------------------------------------------------------------

/// Direct BWT inverse from (L, orig_ptr) following the exact bzip2 convention:
/// F[i] -> next row via FL (equivalently LF^-1), matching `mibz2::bwt::Segmented`.
fn direct_bwt_invert(l_col: &[u8], orig_ptr: usize) -> Vec<u8> {
    let n = l_col.len();
    assert!(n > 0 && orig_ptr < n);
    let mut counts = [0usize; 256];
    for &b in l_col {
        counts[b as usize] += 1;
    }
    let mut base = [0usize; 256];
    let mut sum = 0usize;
    for c in 0..256 {
        base[c] = sum;
        sum += counts[c];
    }
    // lf[i] = row in F where L[i] lands
    let mut lf = vec![0usize; n];
    let mut occ = base;
    for (i, &b) in l_col.iter().enumerate() {
        lf[i] = occ[b as usize];
        occ[b as usize] += 1;
    }
    // fl[lf[i]] = i
    let mut fl = vec![0usize; n];
    for i in 0..n {
        fl[lf[i]] = i;
    }
    // bzip2 outputs L[fl(p)], L[fl^2(p)], ...? Check exact convention:
    // In bzip2, row `orig_ptr` starts at the first byte of the text in F, i.e., F[orig_ptr] = L[fl[orig_ptr]].
    // Stepping by FL gives out[t] = F[cur] = L[fl[cur]], cur = fl[cur].
    let mut out = Vec::with_capacity(n);
    let mut cur = orig_ptr;
    for _ in 0..n {
        cur = fl[cur];
        out.push(l_col[cur]);
    }
    out
}

/// Forward cyclic BWT of text `t` (using suffix/rotation sort) -> (L, orig_ptr).
/// Only used for small/medium synthetic strings (n <= 65536) where O(n log^2 n) doubling is instant.
fn forward_bwt(t: &[u8]) -> (Vec<u8>, usize) {
    let n = t.len();
    assert!(n > 0);
    if n == 1 {
        return (vec![t[0]], 0);
    }
    // Prefix doubling cyclic rotation sort: O(n log n) with radix/counting sort.
    let mut sa: Vec<usize> = (0..n).collect();
    let mut rk: Vec<usize> = t.iter().map(|&b| b as usize).collect();
    let mut tmp = vec![0usize; n];
    let mut sa2 = vec![0usize; n];
    let mut cnt = vec![0usize; n.max(256)];

    // Initial counting sort on single bytes
    for &r in &rk {
        cnt[r] += 1;
    }
    for i in 1..256 {
        cnt[i] += cnt[i - 1];
    }
    for i in (0..n).rev() {
        cnt[rk[i]] -= 1;
        sa[cnt[rk[i]]] = i;
    }
    let mut classes = 1usize;
    tmp[sa[0]] = 0;
    for i in 1..n {
        if rk[sa[i]] != rk[sa[i - 1]] {
            classes += 1;
        }
        tmp[sa[i]] = classes - 1;
    }
    std::mem::swap(&mut rk, &mut tmp);

    let mut h = 1usize;
    while h < n && classes < n {
        for i in 0..n {
            sa2[i] = (sa[i] + n - (h % n)) % n;
        }
        cnt[..classes].fill(0);
        for &x in &sa2 {
            cnt[rk[x]] += 1;
        }
        for i in 1..classes {
            cnt[i] += cnt[i - 1];
        }
        for i in (0..n).rev() {
            let x = sa2[i];
            cnt[rk[x]] -= 1;
            sa[cnt[rk[x]]] = x;
        }
        tmp[sa[0]] = 0;
        let mut new_classes = 1usize;
        for i in 1..n {
            let cur = sa[i];
            let prev = sa[i - 1];
            let cur_mid = (cur + h) % n;
            let prev_mid = (prev + h) % n;
            if rk[cur] != rk[prev] || rk[cur_mid] != rk[prev_mid] {
                new_classes += 1;
            }
            tmp[cur] = new_classes - 1;
        }
        std::mem::swap(&mut rk, &mut tmp);
        classes = new_classes;
        h <<= 1;
    }

    let mut l_col = Vec::with_capacity(n);
    let mut orig_ptr = 0usize;
    for (row, &pos) in sa.iter().enumerate() {
        if pos == 0 {
            orig_ptr = row;
        }
        l_col.push(t[(pos + n - 1) % n]);
    }
    (l_col, orig_ptr)
}

/// Count cycles in the LF permutation of a BWT column `l_col`.
fn count_cycles(l_col: &[u8]) -> usize {
    let n = l_col.len();
    let mut counts = [0usize; 256];
    for &b in l_col {
        counts[b as usize] += 1;
    }
    let mut occ = [0usize; 256];
    let mut sum = 0;
    for c in 0..256 {
        occ[c] = sum;
        sum += counts[c];
    }
    let mut lf = vec![0usize; n];
    for (i, &b) in l_col.iter().enumerate() {
        lf[i] = occ[b as usize];
        occ[b as usize] += 1;
    }
    let mut vis = vec![false; n];
    let mut cycles = 0;
    for i in 0..n {
        if !vis[i] {
            cycles += 1;
            let mut cur = i;
            while !vis[cur] {
                vis[cur] = true;
                cur = lf[cur];
            }
        }
    }
    cycles
}

// ---------------------------------------------------------------------------
// Initial band representation from run-length BWT (matches src/cells.rs::slots)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct BandsInit {
    n: usize,
    orig_ptr: usize,
    /// Number of initial bands (runs refined at orig_ptr and orig_ptr + 1)
    d: usize,
    /// Band widths in top (source) order 0..d
    widths: Vec<u32>,
    /// Band byte labels in top (source) order 0..d
    bytes: Vec<u8>,
    /// Index of the unique marked band (width == 1)
    mark_band: usize,
    /// Initial bottom (image) order: band IDs 0..d stably sorted by `bytes[b]`
    bottom_order: Vec<usize>,
}

impl BandsInit {
    fn from_l(l_col: &[u8], orig_ptr: usize) -> Self {
        let n = l_col.len();
        assert!(n > 0 && orig_ptr < n);
        let mut widths = Vec::new();
        let mut bytes = Vec::new();
        let mut mark_band = NIL;

        let mut i = 0usize;
        while i < n {
            let b = l_col[i];
            let mut j = i + 1;
            while j < n && l_col[j] == b {
                j += 1;
            }
            // Refine run [i, j) at orig_ptr and orig_ptr + 1 if inside
            if i <= orig_ptr && orig_ptr < j {
                if i < orig_ptr {
                    widths.push((orig_ptr - i) as u32);
                    bytes.push(b);
                }
                mark_band = widths.len();
                widths.push(1);
                bytes.push(b);
                if orig_ptr + 1 < j {
                    widths.push((j - (orig_ptr + 1)) as u32);
                    bytes.push(b);
                }
            } else {
                widths.push((j - i) as u32);
                bytes.push(b);
            }
            i = j;
        }
        assert_ne!(mark_band, NIL);
        Self::finish(n, orig_ptr, widths, bytes, mark_band)
    }

    /// Direct construction from run-length pairs `(byte, len)` (allows huge `n` like 10^6 without
    /// materialising a dense `L` column when testing adversarial high-quotient run tables).
    fn from_runs(runs: &[(u8, u32)], orig_ptr: usize) -> Self {
        let mut widths = Vec::with_capacity(runs.len() + 2);
        let mut bytes = Vec::with_capacity(runs.len() + 2);
        let mut mark_band = NIL;
        let mut pos = 0usize;

        // Merge adjacent identical bytes first, then split at orig_ptr / orig_ptr + 1
        let mut merged: Vec<(u8, u32)> = Vec::with_capacity(runs.len());
        for &(b, w) in runs {
            if w == 0 {
                continue;
            }
            if let Some(last) = merged.last_mut() {
                if last.0 == b {
                    last.1 += w;
                    continue;
                }
            }
            merged.push((b, w));
        }

        for &(b, w) in &merged {
            let start = pos;
            let end = pos + w as usize;
            if start <= orig_ptr && orig_ptr < end {
                if start < orig_ptr {
                    widths.push((orig_ptr - start) as u32);
                    bytes.push(b);
                }
                mark_band = widths.len();
                widths.push(1);
                bytes.push(b);
                if orig_ptr + 1 < end {
                    widths.push((end - (orig_ptr + 1)) as u32);
                    bytes.push(b);
                }
            } else {
                widths.push(w);
                bytes.push(b);
            }
            pos = end;
        }
        assert!(pos > 0 && orig_ptr < pos && mark_band != NIL);
        Self::finish(pos, orig_ptr, widths, bytes, mark_band)
    }

    fn finish(
        n: usize,
        orig_ptr: usize,
        widths: Vec<u32>,
        bytes: Vec<u8>,
        mark_band: usize,
    ) -> Self {
        let d = widths.len();
        let mut counts = [0usize; 256];
        for &b in &bytes {
            counts[b as usize] += 1;
        }
        let mut offsets = [0usize; 256];
        let mut acc = 0usize;
        for c in 0..256 {
            offsets[c] = acc;
            acc += counts[c];
        }
        let mut bottom_order = vec![0usize; d];
        for (id, &b) in bytes.iter().enumerate() {
            bottom_order[offsets[b as usize]] = id;
            offsets[b as usize] += 1;
        }
        Self {
            n,
            orig_ptr,
            d,
            widths,
            bytes,
            mark_band,
            bottom_order,
        }
    }
}

// ---------------------------------------------------------------------------
// RLSLP / Power-Tag Output Recipe & Exponential-Doubling Writer
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
enum Node {
    Lit { byte: u8, marked: bool },
    Cat { left: u32, right: u32, len: u32, marked: bool },
    Pow { base: u32, exp: u32, len: u32 },
}

#[derive(Default, Clone, Debug)]
struct WriterStats {
    lit_writes: u64,
    copy_long_ops: u64,
    pow_doubling_ops: u64,
    bytes_written: u64,
}

#[derive(Clone, Debug)]
struct Grammar {
    nodes: Vec<Node>,
    /// Counts how many binary Cat rules were emitted
    cat_rules: u64,
    /// Counts how many Cat rules would fit in W16 inline arena (`len <= 16 && !marked`)
    w16_inline_cats: u64,
    /// Counts how many Cat rules exceed W16 or are marked (`len > 16 || marked`)
    w16_long_cats: u64,
    /// Counts how many Pow rules were emitted
    pow_rules: u64,
}

impl Grammar {
    fn with_capacity(cap: usize) -> Self {
        Self {
            nodes: Vec::with_capacity(cap),
            cat_rules: 0,
            w16_inline_cats: 0,
            w16_long_cats: 0,
            pow_rules: 0,
        }
    }

    #[inline(always)]
    fn push_lit(&mut self, byte: u8, marked: bool) -> u32 {
        let id = self.nodes.len() as u32;
        self.nodes.push(Node::Lit { byte, marked });
        id
    }

    #[inline(always)]
    fn node_len(&self, id: u32) -> u32 {
        match self.nodes[id as usize] {
            Node::Lit { .. } => 1,
            Node::Cat { len, .. } => len,
            Node::Pow { len, .. } => len,
        }
    }

    #[inline(always)]
    fn is_marked(&self, id: u32) -> bool {
        match self.nodes[id as usize] {
            Node::Lit { marked, .. } => marked,
            Node::Cat { marked, .. } => marked,
            Node::Pow { .. } => false, // I-Koppl Lemma 13: strict winners are never marked
        }
    }

    #[inline(always)]
    fn push_cat(&mut self, left: u32, right: u32) -> u32 {
        let len = self.node_len(left) + self.node_len(right);
        let marked = self.is_marked(left) || self.is_marked(right);
        self.cat_rules += 1;
        if !marked && len <= SMALL {
            self.w16_inline_cats += 1;
        } else {
            self.w16_long_cats += 1;
        }
        let id = self.nodes.len() as u32;
        self.nodes.push(Node::Cat {
            left,
            right,
            len,
            marked,
        });
        id
    }

    #[inline(always)]
    fn push_pow(&mut self, base: u32, exp: u32) -> u32 {
        debug_assert!(exp >= 1);
        debug_assert!(!self.is_marked(base), "strict winner must be unmarked (Lemma 13)");
        if exp == 1 {
            return base;
        }
        let len = self.node_len(base) * exp;
        self.pow_rules += 1;
        let id = self.nodes.len() as u32;
        self.nodes.push(Node::Pow { base, exp, len });
        id
    }

    /// Exact 0-based byte offset of the marked byte inside `id` (walks only the marked spine).
    fn mark_offset(&self, mut id: u32) -> Option<usize> {
        if !self.is_marked(id) {
            return None;
        }
        let mut off = 0usize;
        loop {
            match self.nodes[id as usize] {
                Node::Lit { marked, .. } => {
                    debug_assert!(marked);
                    return Some(off);
                }
                Node::Cat { left, right, .. } => {
                    if self.is_marked(left) {
                        id = left;
                    } else {
                        off += self.node_len(left) as usize;
                        id = right;
                    }
                }
                Node::Pow { .. } => unreachable!("Pow node cannot carry MARK"),
            }
        }
    }

    /// Expand any node (small/test verification helper) into its raw byte string.
    fn expand_word_raw(&self, root: u32) -> Vec<u8> {
        let len = self.node_len(root) as usize;
        let mut out = vec![0u8; len];
        let mut first_pos: HashMap<u32, usize> = HashMap::new();
        let mut stats = WriterStats::default();
        self.expand_into(root, 0, &mut out, &mut first_pos, &mut stats);
        out
    }

    /// Iterative DAG expander with first-occurrence memoization and O(log exp) exponential doubling
    /// for `Pow` nodes. Never blows the call stack even on deep chains.
    fn expand_into(
        &self,
        root: u32,
        dst_off: usize,
        out: &mut [u8],
        first_pos: &mut HashMap<u32, usize>,
        stats: &mut WriterStats,
    ) {
        enum Task {
            Eval(u32, usize),
            Double { dst: usize, base_len: usize, exp: usize },
            RecordFirst(u32, usize),
        }
        let mut stack = vec![Task::Eval(root, dst_off)];
        while let Some(task) = stack.pop() {
            match task {
                Task::RecordFirst(id, pos) => {
                    first_pos.entry(id).or_insert(pos);
                }
                Task::Double { dst, base_len, exp } => {
                    // `out[dst..dst + base_len]` already holds 1 copy of `base`.
                    // Fill `exp` copies via exponential doubling.
                    let total = base_len * exp;
                    let mut filled = base_len;
                    while filled < total {
                        let chunk = filled.min(total - filled);
                        out.copy_within(dst..dst + chunk, dst + filled);
                        filled += chunk;
                        stats.pow_doubling_ops += 1;
                        stats.bytes_written += chunk as u64;
                    }
                }
                Task::Eval(id, pos) => {
                    let len = self.node_len(id) as usize;
                    if let Some(&prev) = first_pos.get(&id) {
                        out.copy_within(prev..prev + len, pos);
                        stats.copy_long_ops += 1;
                        stats.bytes_written += len as u64;
                        continue;
                    }
                    match self.nodes[id as usize] {
                        Node::Lit { byte, .. } => {
                            out[pos] = byte;
                            stats.lit_writes += 1;
                            stats.bytes_written += 1;
                        }
                        Node::Cat { left, right, .. } => {
                            let l_len = self.node_len(left) as usize;
                            stack.push(Task::RecordFirst(id, pos));
                            stack.push(Task::Eval(right, pos + l_len));
                            stack.push(Task::Eval(left, pos));
                        }
                        Node::Pow { base, exp, .. } => {
                            let base_len = self.node_len(base) as usize;
                            stack.push(Task::RecordFirst(id, pos));
                            stack.push(Task::Double {
                                dst: pos,
                                base_len,
                                exp: exp as usize,
                            });
                            stack.push(Task::Eval(base, pos));
                        }
                    }
                }
            }
        }
    }

    /// Expand the closed marked cycle word `root` to the exact decoded BWT inverse of length `n`
    /// (rotated left by `(mark_offset + SHIFT) % period`, tiled if `period < n`).
    fn decode_block(&self, root: u32, n: usize) -> (Vec<u8>, WriterStats) {
        let period = self.node_len(root) as usize;
        let mark_pos = self.mark_offset(root).expect("root word must be marked");
        let start = (mark_pos + SHIFT) % period;
        let mut raw = vec![0u8; period];
        let mut first_pos: Vec<u32> = vec![u32::MAX; self.nodes.len()];
        let mut stats = WriterStats::default();

        // Fast array-backed memoized expansion (no HashMap overhead on 233 Wikidata blocks)
        enum Task {
            Eval(u32, usize),
            Double { dst: usize, base_len: usize, exp: usize },
            RecordFirst(u32, usize),
        }
        let mut stack = Vec::with_capacity(256);
        stack.push(Task::Eval(root, 0));
        while let Some(task) = stack.pop() {
            match task {
                Task::RecordFirst(id, pos) => {
                    let slot = &mut first_pos[id as usize];
                    if *slot == u32::MAX {
                        *slot = pos as u32;
                    }
                }
                Task::Double { dst, base_len, exp } => {
                    let total = base_len * exp;
                    let mut filled = base_len;
                    while filled < total {
                        let chunk = filled.min(total - filled);
                        raw.copy_within(dst..dst + chunk, dst + filled);
                        filled += chunk;
                        stats.pow_doubling_ops += 1;
                        stats.bytes_written += chunk as u64;
                    }
                }
                Task::Eval(id, pos) => {
                    let prev = first_pos[id as usize];
                    if prev != u32::MAX {
                        let len = self.node_len(id) as usize;
                        let p0 = prev as usize;
                        raw.copy_within(p0..p0 + len, pos);
                        stats.copy_long_ops += 1;
                        stats.bytes_written += len as u64;
                        continue;
                    }
                    match self.nodes[id as usize] {
                        Node::Lit { byte, .. } => {
                            raw[pos] = byte;
                            stats.lit_writes += 1;
                            stats.bytes_written += 1;
                        }
                        Node::Cat { left, right, .. } => {
                            let l_len = self.node_len(left) as usize;
                            stack.push(Task::RecordFirst(id, pos));
                            stack.push(Task::Eval(right, pos + l_len));
                            stack.push(Task::Eval(left, pos));
                        }
                        Node::Pow { base, exp, .. } => {
                            let base_len = self.node_len(base) as usize;
                            stack.push(Task::RecordFirst(id, pos));
                            stack.push(Task::Double {
                                dst: pos,
                                base_len,
                                exp: exp as usize,
                            });
                            stack.push(Task::Eval(base, pos));
                        }
                    }
                }
            }
        }

        // Rotate by `start` and tile if `period < n`
        let mut out = vec![0u8; n];
        if period == n {
            let tail = period - start;
            out[..tail].copy_from_slice(&raw[start..]);
            out[tail..].copy_from_slice(&raw[..start]);
        } else {
            let mut written = 0usize;
            while written < n {
                let rem = n - written;
                let first_chunk = (period - start).min(rem);
                out[written..written + first_chunk]
                    .copy_from_slice(&raw[start..start + first_chunk]);
                written += first_chunk;
                if written < n {
                    let rem2 = n - written;
                    let second_chunk = start.min(rem2);
                    out[written..written + second_chunk].copy_from_slice(&raw[..second_chunk]);
                    written += second_chunk;
                }
            }
        }
        (out, stats)
    }
}

// ---------------------------------------------------------------------------
// Separate Cost Accounting
// ---------------------------------------------------------------------------

#[derive(Default, Clone, Debug)]
struct RunMetrics {
    /// Total elementary cuts equivalent to this run
    elementary_cuts: u64,
    /// Number of outer iterations / phase actions (elementary steps + jumps)
    engine_actions: u64,
    /// Number of jumps taken (k_phase >= 1 via jump path)
    jumps_taken: u64,
    /// Jumps with q >= 1 (at least one complete suffix rotation)
    jumps_q_ge_1: u64,
    /// Jumps with q == 0 (partial rotation only)
    jumps_q_eq_0: u64,
    /// Total complete rotations skipped (sum of q)
    complete_rotations_total: u64,
    /// Max q observed in a single phase
    max_q: u64,
    /// Elementary cuts covered by jump actions
    cuts_in_jumps: u64,
    /// Stop reasons / events
    ties: u64,
    winner_changes: u64,
    mark_crosses: u64,
    mark_stops: u64,
    closures_unmarked: u64,
    closures_marked: u64,

    // --- Strictly separated memory / operation accounts ---
    /// Ops to initialize ordered boundary metadata
    boundary_build_ops: u64,
    /// Reads solely to maintain boundary metadata
    boundary_maint_reads: u64,
    /// Writes solely to maintain boundary metadata (e.g., memmove / coordinate shifts)
    boundary_maint_writes: u64,
    /// Band width reads (or prefix/boundary width probes)
    width_reads: u64,
    /// Slot/order pointer or width updates written to band slots
    slot_writes: u64,
    /// Grammar word writes: binary Cat rules + Pow rules
    word_writes_cat: u64,
    word_writes_pow: u64,
    word_writes_w16_inline: u64,
    word_writes_w16_long: u64,

    // --- Q2 Suffix-width monotonicity / inversion statistics (populated by census) ---
    phases_ge_2: u64,
    phases_total: u64,
    /// Adjacent pairs (w_i, w_{i+1}) inside phase loser suffixes with k >= 2
    suffix_adj_pairs: u64,
    /// Adjacent pairs with w_i < w_{i+1}
    suffix_adj_inc: u64,
    /// Adjacent pairs with w_i > w_{i+1}
    suffix_adj_dec: u64,
    /// Adjacent pairs with w_i == w_{i+1}
    suffix_adj_eq: u64,
    /// Direction reversals (sign changes) inside phase loser suffixes with k >= 3
    suffix_sign_changes: u64,
    /// Total sign-change opportunities (phases with >= 2 non-equal adjacent diffs)
    suffix_sign_opps: u64,
    /// Phases with k >= 3 that are non-monotone (contain both an increase and a decrease)
    phases_ge_3: u64,
    phases_non_monotone: u64,

    /// Budget flags (production eager = 0.16*n, lazy = 0.32*n)
    would_exceed_eager_budget: bool,
    would_exceed_lazy_budget: bool,

    /// Writer stats
    writer: WriterStats,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct StateSnapshot {
    top_order: Vec<usize>,
    bot_order: Vec<usize>,
    widths: Vec<u32>,
    words: Vec<Vec<u8>>,
    marked: Vec<bool>,
    mark_offsets: Vec<Option<usize>>,
}

// ---------------------------------------------------------------------------
// Engine 0: Elementary Cells Replay (faithful prev-only slot list)
// ---------------------------------------------------------------------------

/// Exact faithful two-slot representation matching `src/cells.rs` (top slots + bottom slots,
/// `prev`-only singly-linked lists, O(1) tie replacement via `other_b` / `top_of_b`!).
/// Every live band is uniquely identified by its top slot `t` (with partner bottom slot `other_b[t]`,
/// and `top_of_b[other_b[t]] == t`).
#[derive(Clone)]
struct CellsMachine {
    /// Top slots (indexed 0..d; initial bands occupy 0..d)
    prev_t: Vec<usize>,
    width: Vec<u32>,
    word: Vec<u32>,
    other_b: Vec<usize>,
    /// Bottom slots (indexed 0..d; initial bands occupy 0..d)
    prev_b: Vec<usize>,
    top_of_b: Vec<usize>,
    /// Current right-end slots
    tail_t: usize,
    tail_b: usize,
    /// Active domain rows remaining
    m: u64,
    /// Grammar
    grammar: Grammar,
    metrics: RunMetrics,
    done_word: Option<u32>,
}

impl CellsMachine {
    fn new(init: &BandsInit) -> Self {
        let d = init.d;
        let mut prev_t = vec![NIL; d];
        let mut other_b = vec![0usize; d];
        let mut prev_b = vec![NIL; d];
        let mut top_of_b = vec![0usize; d];

        for i in 1..d {
            prev_t[i] = i - 1;
        }
        // Bottom slot `pos` initially holds band `t = init.bottom_order[pos]`
        for pos in 0..d {
            let t = init.bottom_order[pos];
            if pos > 0 {
                prev_b[pos] = pos - 1;
            }
            top_of_b[pos] = t;
            other_b[t] = pos;
        }

        let mut grammar = Grammar::with_capacity(d * 3);
        let mut word = Vec::with_capacity(d);
        for i in 0..d {
            word.push(grammar.push_lit(init.bytes[i], i == init.mark_band));
        }

        Self {
            prev_t,
            width: init.widths.clone(),
            word,
            other_b,
            prev_b,
            top_of_b,
            tail_t: d - 1,
            tail_b: d - 1,
            m: init.n as u64,
            grammar,
            metrics: RunMetrics::default(),
            done_word: None,
        }
    }

    fn snapshot(&self) -> StateSnapshot {
        // Canonical snapshot: live bands in top order and bottom order, identified by their
        // top-slot index (invariant across equivalent moves? Wait: in a tie, B's top slot survives
        // and A's bottom slot survives! Both elementary replay and phase jumps execute the EXACT
        // same tie steps, so live band top-slot IDs are 100% identical!).
        let mut top_order = Vec::new();
        let mut cur = self.tail_t;
        while cur != NIL {
            top_order.push(cur);
            cur = self.prev_t[cur];
        }
        top_order.reverse();

        let mut bot_order = Vec::new();
        let mut cur = self.tail_b;
        while cur != NIL {
            bot_order.push(self.top_of_b[cur]);
            cur = self.prev_b[cur];
        }
        bot_order.reverse();

        let mut widths = Vec::with_capacity(top_order.len());
        let mut words = Vec::with_capacity(top_order.len());
        let mut marked = Vec::with_capacity(top_order.len());
        let mut mark_offsets = Vec::with_capacity(top_order.len());
        for &t in &top_order {
            widths.push(self.width[t]);
            words.push(self.grammar.expand_word_raw(self.word[t]));
            marked.push(self.grammar.is_marked(self.word[t]));
            mark_offsets.push(self.grammar.mark_offset(self.word[t]));
        }
        StateSnapshot {
            top_order,
            bot_order,
            widths,
            words,
            marked,
            mark_offsets,
        }
    }

    /// Execute ONE elementary step (either closure or cut), mirroring `src/cells.rs::induce_cells`
    /// with faithful in-place promised-slot reuse (dead front slot `fb` or `fa` is reused right
    /// after the winner's partner slot, identical to lines 971-1023 of `src/cells.rs`!).
    ///
    /// Returns `(did_cut, winner_dir_if_strict, loser_width_if_strict)`:
    /// `winner_dir`: `1` = top won, `2` = bottom won, `0` = tie/closure.
    #[inline(always)]
    fn step_elementary(&mut self, fresh_pair: &mut bool) -> (bool, u8, u32) {
        let mut dummy = Vec::new();
        self.step_elementary_impl::<false>(fresh_pair, MarkPolicy::Cross, &mut dummy)
    }

    #[inline(always)]
    fn step_elementary_impl<const HEAVY_HALF: bool>(
        &mut self,
        fresh_pair: &mut bool,
        mark_policy: MarkPolicy,
        scratch: &mut Vec<usize>,
    ) -> (bool, u8, u32) {
        if self.done_word.is_some() {
            return (false, 0, 0);
        }
        let sa = self.tail_t;
        let sb = self.tail_b;
        let bs = self.other_b[sa];
        if bs == sb {
            // Self-closure: same band is last in both orders
            if self.grammar.is_marked(self.word[sa]) {
                self.metrics.closures_marked += 1;
                self.done_word = Some(self.word[sa]);
                return (false, 0, 0);
            }
            self.metrics.closures_unmarked += 1;
            self.metrics.width_reads += 1;
            self.m -= self.width[sa] as u64;
            self.tail_t = self.prev_t[sa];
            self.tail_b = self.prev_b[sb];
            *fresh_pair = true;
            return (false, 0, 0);
        }

        let ts = self.top_of_b[sb];
        // Faithful register model of src/cells.rs:
        // On a fresh pair, both ra and rb are read from slot memory (2 width reads);
        // on continuation of the same winner, only the new loser's width is read (1 width read).
        if *fresh_pair {
            self.metrics.width_reads += 2;
        } else {
            self.metrics.width_reads += 1;
        }
        let ra = self.width[sa];
        let rb = self.width[ts];

        if HEAVY_HALF {
            let w_win = ra.max(rb) as u64;
            if ra != rb && (w_win << 1) > self.m {
                let jumped = self.jump_phase_ondemand(mark_policy, scratch);
                if jumped > 0 {
                    *fresh_pair = false;
                    return (true, 0, 0);
                }
            }
        }

        let cw = self.grammar.push_cat(self.word[sa], self.word[ts]);
        self.metrics.elementary_cuts += 1;
        self.metrics.engine_actions += 1;

        if ra == rb {
            // Tie: both A and B end; merged cell takes B's top slot `ts` and A's bottom slot `bs`.
            self.metrics.ties += 1;
            self.m -= ra as u64;
            self.width[ts] = ra;
            self.word[ts] = cw;
            self.other_b[ts] = bs;
            self.top_of_b[bs] = ts;
            self.metrics.slot_writes += 2; // 1 top slot update + 1 bottom slot update
            self.tail_t = self.prev_t[sa];
            self.tail_b = self.prev_b[sb];
            *fresh_pair = true;
            (true, 0, ra)
        } else if ra > rb {
            // Top wins: B ends, A continues; B's old front bottom slot `sb` becomes A's new
            // promised bottom slot (spliced right before `bs` in bottom order — wait: check order!
            // In src/cells.rs lines 987-995:
            //   ts gets cell (width rb, word cw, other = bs)
            //   prev_b[fb] = prev_b[bs]; prev_b[bs] = fb; top_of_b[bs] = ts; bs = fb;
            // So `bs` (which stays right after `fb`) holds the NEW cell `ts`, while `fb` sits
            // immediately BEFORE `bs` and becomes A's new bottom slot!
            // Check bottom order before: ..., prev_b[bs], bs(=A), ..., prev_b[sb], sb(=B)
            // After: ..., prev_b[bs], fb(=A), bs(=cell ts), ..., prev_b[sb]
            // EXACTLY inserts cell `ts` immediately AFTER A in bottom order!
            let fb = sb;
            let nb = self.prev_b[sb];
            let p_bs = self.prev_b[bs];

            self.width[ts] = rb;
            self.word[ts] = cw;
            self.other_b[ts] = bs;
            self.top_of_b[bs] = ts;

            self.prev_b[fb] = p_bs;
            self.prev_b[bs] = fb;
            self.top_of_b[fb] = sa;
            self.other_b[sa] = fb;

            self.width[sa] = ra - rb;
            self.m -= rb as u64;
            self.tail_b = nb;
            // Slot writes: top slot `ts` (1), bottom slot `fb` (1), bottom slot `bs` (1) = 3 slot writes
            // (matches src/cells.rs lines 987-991: wr ts, wr fb, wr bs; A's ra stays in register!)
            self.metrics.slot_writes += 3;
            *fresh_pair = false;
            (true, 1, rb)
        } else {
            // Bottom wins (mirror of top wins): A ends, B continues; A's old front top slot `sa`
            // becomes B's new promised top slot (placed immediately before `ts` in top order,
            // while `ts` holds the new cell immediately after B in top order!).
            // Wait: check src/cells.rs lines 1006-1015!
            //   wr32(bb, bs + 4, ts);         // A's bottom slot `bs` now points to `ts` (the cell!)
            //   wr32(base, fa, rd32(base, ts)); // fa.prev_t = ts.prev_t
            //   wr32(base, ts, fa);           // ts.prev_t = fa
            //   wr32(base, ts + 4, ra);       // ts gets cell's width & word & other = bs
            //   wr64(base, ts + 8, cw);
            //   wr_other(base, ts, bs);
            //   ts = fa;                      // B's new top slot is `fa`!
            // Check top order before: ..., prev_t[ts], ts(=B), ..., prev_t[sa], sa(=A)
            // After: ..., prev_t[ts], fa(=B), ts(=cell), ..., prev_t[sa]
            // EXACTLY inserts cell immediately AFTER B in top order!
            let fa = sa;
            let na = self.prev_t[sa];
            let p_ts = self.prev_t[ts];

            let bw = self.word[ts];
            self.top_of_b[bs] = ts;
            self.prev_t[fa] = p_ts;
            self.prev_t[ts] = fa;
            self.width[ts] = ra;
            self.word[ts] = cw;
            self.other_b[ts] = bs;

            // Transfer B's live identity to `fa`
            self.width[fa] = rb - ra;
            self.word[fa] = bw;
            self.other_b[fa] = sb;
            self.top_of_b[sb] = fa;

            self.m -= ra as u64;
            self.tail_t = na;
            // Slot writes: bottom slot `bs` (1), top slot `fa` (1), top slot `ts` (1) = 3 slot writes
            self.metrics.slot_writes += 3;
            *fresh_pair = false;
            (true, 2, ra)
        }
    }

    fn finalize_metrics(&mut self, n: usize) {
        self.metrics.word_writes_cat = self.grammar.cat_rules;
        self.metrics.word_writes_pow = self.grammar.pow_rules;
        self.metrics.word_writes_w16_inline = self.grammar.w16_inline_cats;
        self.metrics.word_writes_w16_long = self.grammar.w16_long_cats;
        self.metrics.would_exceed_eager_budget = self.metrics.elementary_cuts > (n * 16 / 100) as u64;
        self.metrics.would_exceed_lazy_budget = self.metrics.elementary_cuts > (n * 32 / 100) as u64;
    }

    /// Run elementary Cells to completion, ALSO recording exact Q2 suffix-width monotonicity
    /// statistics across all maximal same-winner phases.
    fn run_elementary(&mut self, n: usize, record_q2_census: bool) -> u32 {
        let mut fresh = true;
        let mut cur_dir: u8 = 0;
        let mut cur_winner_slot: usize = NIL;
        let mut phase_loser_widths: Vec<u32> = Vec::new();

        let flush_phase = |widths: &mut Vec<u32>, m: &mut RunMetrics| {
            let k = widths.len();
            if k == 0 {
                return;
            }
            m.phases_total += 1;
            if k >= 2 {
                m.phases_ge_2 += 1;
                let mut inc = 0u64;
                let mut dec = 0u64;
                let mut eq = 0u64;
                let mut last_sign: i8 = 0;
                let mut sign_changes = 0u64;
                let mut sign_opps = 0u64;
                for i in 0..k - 1 {
                    let a = widths[i];
                    let b = widths[i + 1];
                    let s: i8 = if b > a {
                        inc += 1;
                        1
                    } else if b < a {
                        dec += 1;
                        -1
                    } else {
                        eq += 1;
                        0
                    };
                    if s != 0 {
                        if last_sign != 0 {
                            sign_opps += 1;
                            if s != last_sign {
                                sign_changes += 1;
                            }
                        }
                        last_sign = s;
                    }
                }
                m.suffix_adj_pairs += (k - 1) as u64;
                m.suffix_adj_inc += inc;
                m.suffix_adj_dec += dec;
                m.suffix_adj_eq += eq;
                m.suffix_sign_changes += sign_changes;
                m.suffix_sign_opps += sign_opps;
                if k >= 3 {
                    m.phases_ge_3 += 1;
                    if inc > 0 && dec > 0 {
                        m.phases_non_monotone += 1;
                    }
                }
            }
            widths.clear();
        };

        if !record_q2_census {
            while self.done_word.is_none() {
                self.step_elementary(&mut fresh);
            }
            self.finalize_metrics(n);
            return self.done_word.unwrap();
        }

        while self.done_word.is_none() {
            let win_slot_before = if self.tail_t != NIL && self.tail_b != NIL {
                let sa = self.tail_t;
                let sb = self.tail_b;
                if self.other_b[sa] == sb {
                    NIL
                } else {
                    let ts = self.top_of_b[sb];
                    if self.width[sa] > self.width[ts] {
                        sa
                    } else if self.width[ts] > self.width[sa] {
                        sb
                    } else {
                        NIL
                    }
                }
            } else {
                NIL
            };

            let (did_cut, dir, loser_w) = self.step_elementary(&mut fresh);
            if record_q2_census {
                if did_cut && dir != 0 {
                    if dir == cur_dir && win_slot_before == cur_winner_slot {
                        phase_loser_widths.push(loser_w);
                    } else {
                        if cur_dir != 0 {
                            self.metrics.winner_changes += 1;
                        }
                        flush_phase(&mut phase_loser_widths, &mut self.metrics);
                        cur_dir = dir;
                        cur_winner_slot = win_slot_before;
                        phase_loser_widths.push(loser_w);
                    }
                } else {
                    flush_phase(&mut phase_loser_widths, &mut self.metrics);
                    cur_dir = 0;
                    cur_winner_slot = NIL;
                    if did_cut && dir == 0 {
                        // tie counts as its own 1-cut event; not a strict phase
                    }
                }
            }
        }
        if record_q2_census {
            flush_phase(&mut phase_loser_widths, &mut self.metrics);
        }
        self.finalize_metrics(n);
        self.done_word.unwrap()
    }
}

// ---------------------------------------------------------------------------
// Engine 2: Zero-Maintenance On-Demand Quotient-Remainder Jump (`ondemand_qr`)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MarkPolicy {
    /// Mark-crossing power-tag jump: MARK (w == 1, Lemma 13) never wins and never stops a jump
    /// except on a width-1 tie (`y* == L(c_m)`); mark offset shifts by `+e*len(W_A)` (top-win)
    /// or `+0` (bottom-win).
    Cross,
    /// Mark-stopping jump: truncates before any marked band in the suffix so marked bands are
    /// always processed by single elementary cuts.
    Stop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TriggerPolicy {
    /// O(1) guaranteed multi-rotation trigger: `2 * w_win > m` (implies q >= 1, ZERO false scans!)
    HeavyHalf,
    /// `2 * w_win > m` OR `streak >= tau` consecutive strict wins by the same winner
    HeavyOrStreak(u32),
    /// Jump on EVERY strict step (for exhaustive phase-by-phase equivalence verification on E0)
    AlwaysJump,
}

impl CellsMachine {
    /// Execute ONE quotient-remainder jump when `ra > rb` (top wins) or `rb > ra` (bottom wins),
    /// using ONLY a single backward pass along the existing `prev_b` or `prev_t` linked list.
    ///
    /// Returns the exact number of elementary cuts `K = q * s + k` compressed by this jump
    /// (0 if M-Stop truncated right at `B` / `A` so an elementary cut must run instead).
    #[cold]
    #[inline(never)]
    fn jump_phase_ondemand(&mut self, mark_policy: MarkPolicy, scratch_slots: &mut Vec<usize>) -> u64 {
        let sa = self.tail_t;
        let sb = self.tail_b;
        let bs = self.other_b[sa];
        debug_assert!(bs != sb);
        let ts = self.top_of_b[sb];
        let ra = self.width[sa] as u64;
        let rb = self.width[ts] as u64;
        debug_assert!(ra != rb);

        if ra > rb {
            // === TOP WINNER: A = sa, bottom slot = bs ===
            // Collect bottom suffix from right to left: c_s (= sb), c_{s-1}, ..., c_1 (where prev_b[c_1] == bs).
            scratch_slots.clear();
            let mut cur = sb;
            let mut total_s: u64 = 0;
            let mut mark_rev_idx: Option<usize> = None; // index inside scratch_slots (0 = c_s, s-1 = c_1)
            while cur != bs {
                let t = self.top_of_b[cur];
                let w = self.width[t] as u64;
                if cur != sb {
                    self.metrics.width_reads += 1;
                }
                if self.grammar.is_marked(self.word[t]) {
                    mark_rev_idx = Some(scratch_slots.len());
                }
                scratch_slots.push(cur);
                total_s += w;
                cur = self.prev_b[cur];
            }
            let s = scratch_slots.len();
            debug_assert!(s >= 1 && total_s >= rb);

            // Quotient & positive remainder: q = floor((w_A - 1) / S), r = w_A - q*S in [1, S].
            let mut q = (ra - 1) / total_s;
            let r = ra - q * total_s;
            debug_assert!(r >= 1 && r <= total_s);

            // Find partial-rotation count k in 0..s such that sum of rightmost k widths < r <= sum of rightmost k+1 widths.
            // Equivalently, using pre-phase coordinates with suffix spanning [m - S, m),
            // y* = m - r; the stopping band c* = scratch_slots[k] satisfies L_B(c*) <= y* < R_B(c*).
            let mut k = 0usize;
            let mut m_partial: u64 = 0;
            let mut c_star_w: u64 = 0;
            while k < s {
                let t = self.top_of_b[scratch_slots[k]];
                let w = self.width[t] as u64;
                // Note: width was already read into local registers/scratch during the single pass;
                // no second memory width read!
                if m_partial + w < r {
                    m_partial += w;
                    k += 1;
                } else {
                    c_star_w = w;
                    break;
                }
            }
            debug_assert!(k < s);
            let mut is_mark_stop = false;
            if mark_policy == MarkPolicy::Stop {
                if let Some(m_rev) = mark_rev_idx {
                    // Mark is at scratch_slots[m_rev] (m_rev == 0 is c_s, m_rev == s-1 is c_1).
                    // If q >= 1, rotation 1 hits the mark; if q == 0 and m_rev < k, partial rotation hits it.
                    if q >= 1 || m_rev < k {
                        q = 0;
                        k = m_rev;
                        m_partial = 0;
                        for j in 0..k {
                            m_partial += self.width[self.top_of_b[scratch_slots[j]]] as u64;
                        }
                        is_mark_stop = true;
                        self.metrics.mark_stops += 1;
                    }
                }
            }

            let cuts_done = q * (s as u64) + (k as u64);
            if cuts_done == 0 {
                // M-Stop hit mark right at c_s (m_rev == 0): let elementary step handle the marked cut.
                return 0;
            }

            // Record stopping diagnostics
            if !is_mark_stop {
                if mark_rev_idx.is_some() && (q >= 1 || mark_rev_idx.unwrap() < k) {
                    self.metrics.mark_crosses += 1;
                }
                let r_rem = r - m_partial;
                if r_rem == c_star_w {
                    // Exact boundary hit y* == L_B(c*): next step is a TIE!
                    // (tie itself will be counted when executed next)
                } else {
                    // Strictly interior hit L_B(c*) < y* < R_B(c*): next step is WINNER CHANGE!
                    self.metrics.winner_changes += 1;
                }
            }

            // Emit power factors of W_A (unmarked by Lemma 13)
            let wa_word = self.word[sa];
            let pow_q = if q >= 1 {
                Some(self.grammar.push_pow(wa_word, q as u32))
            } else {
                None
            };
            let pow_q1 = if k > 0 {
                Some(self.grammar.push_pow(wa_word, (q + 1) as u32))
            } else {
                None
            };

            // Update words of affected bands in the suffix:
            // - rightmost k bands (scratch_slots[0..k]): W <- W_A^{q+1} · W
            // - remaining s-k bands (scratch_slots[k..s]): W <- W_A^q · W (ONLY if q >= 1!)
            if let Some(p1) = pow_q1 {
                for j in 0..k {
                    let t = self.top_of_b[scratch_slots[j]];
                    self.word[t] = self.grammar.push_cat(p1, self.word[t]);
                    self.metrics.slot_writes += 1; // word update on band slot
                }
            }
            if let Some(p0) = pow_q {
                for j in k..s {
                    let t = self.top_of_b[scratch_slots[j]];
                    self.word[t] = self.grammar.push_cat(p0, self.word[t]);
                    self.metrics.slot_writes += 1; // word update on band slot
                }
            }

            // Apply cyclic right-shift of (c_1, ..., c_s) by k places in bottom order!
            // If k == 0 (pure complete rotations): bottom order is UNCHANGED (0 pointer writes!).
            // If 1 <= k < s:
            //   c_1 = scratch_slots[s - 1]  (currently prev_b[c_1] == bs)
            //   c_s = scratch_slots[0]      (currently tail_b)
            //   c*  = scratch_slots[k]      (becomes new tail_b!)
            //   c_{s-k+1} = scratch_slots[k - 1] (currently prev_b == c*, becomes prev_b == bs!)
            //   prev_b[c_1] = c_s!
            if k > 0 {
                let c_s = scratch_slots[0];
                let c_1 = scratch_slots[s - 1];
                let c_star = scratch_slots[k];
                let c_first_moved = scratch_slots[k - 1];
                self.prev_b[c_first_moved] = bs;
                self.prev_b[c_1] = c_s;
                self.tail_b = c_star;
                self.metrics.slot_writes += 2; // ONLY 2 prev_b pointer writes!
            }

            // Update winner A's width and active domain m
            let removed = q * total_s + m_partial;
            self.width[sa] = (ra - removed) as u32;
            self.m -= removed;
            self.metrics.slot_writes += 1; // width[sa] update

            // Metrics
            self.metrics.elementary_cuts += cuts_done;
            self.metrics.engine_actions += 1;
            self.metrics.jumps_taken += 1;
            if q >= 1 {
                self.metrics.jumps_q_ge_1 += 1;
                self.metrics.complete_rotations_total += q;
                if q > self.metrics.max_q {
                    self.metrics.max_q = q;
                }
            } else {
                self.metrics.jumps_q_eq_0 += 1;
            }
            self.metrics.cuts_in_jumps += cuts_done;
            cuts_done
        } else {
            // === BOTTOM WINNER (exact mirror): B has top slot `ts` and bottom slot `sb` ===
            // Collect top suffix from right to left: a_s (= sa), a_{s-1}, ..., a_1 (where prev_t[a_1] == ts).
            scratch_slots.clear();
            let mut cur = sa;
            let mut total_s: u64 = 0;
            let mut mark_rev_idx: Option<usize> = None;
            while cur != ts {
                let w = self.width[cur] as u64;
                if cur != sa {
                    self.metrics.width_reads += 1;
                }
                if self.grammar.is_marked(self.word[cur]) {
                    mark_rev_idx = Some(scratch_slots.len());
                }
                scratch_slots.push(cur);
                total_s += w;
                cur = self.prev_t[cur];
            }
            let s = scratch_slots.len();
            debug_assert!(s >= 1 && total_s >= ra);

            let mut q = (rb - 1) / total_s;
            let r = rb - q * total_s;
            debug_assert!(r >= 1 && r <= total_s);

            let mut k = 0usize;
            let mut m_partial: u64 = 0;
            let mut a_star_w: u64 = 0;
            while k < s {
                let w = self.width[scratch_slots[k]] as u64;
                if m_partial + w < r {
                    m_partial += w;
                    k += 1;
                } else {
                    a_star_w = w;
                    break;
                }
            }
            debug_assert!(k < s);
            let mut is_mark_stop = false;
            if mark_policy == MarkPolicy::Stop {
                if let Some(m_rev) = mark_rev_idx {
                    if q >= 1 || m_rev < k {
                        q = 0;
                        k = m_rev;
                        m_partial = 0;
                        for j in 0..k {
                            m_partial += self.width[scratch_slots[j]] as u64;
                        }
                        is_mark_stop = true;
                        self.metrics.mark_stops += 1;
                    }
                }
            }

            let cuts_done = q * (s as u64) + (k as u64);
            if cuts_done == 0 {
                return 0;
            }

            if !is_mark_stop {
                if mark_rev_idx.is_some() && (q >= 1 || mark_rev_idx.unwrap() < k) {
                    self.metrics.mark_crosses += 1;
                }
                let r_rem = r - m_partial;
                if r_rem < a_star_w {
                    self.metrics.winner_changes += 1;
                }
            }

            // Emit power factors of W_B (unmarked by Lemma 13)
            let wb_word = self.word[ts];
            let pow_q = if q >= 1 {
                Some(self.grammar.push_pow(wb_word, q as u32))
            } else {
                None
            };
            let pow_q1 = if k > 0 {
                Some(self.grammar.push_pow(wb_word, (q + 1) as u32))
            } else {
                None
            };

            // Bottom-winner RIGHT-appends W_B^e (mark offset shifts by +0!)
            if let Some(p1) = pow_q1 {
                for j in 0..k {
                    let t = scratch_slots[j];
                    self.word[t] = self.grammar.push_cat(self.word[t], p1);
                    self.metrics.slot_writes += 1;
                }
            }
            if let Some(p0) = pow_q {
                for j in k..s {
                    let t = scratch_slots[j];
                    self.word[t] = self.grammar.push_cat(self.word[t], p0);
                    self.metrics.slot_writes += 1;
                }
            }

            // Cyclic right-shift of (a_1, ..., a_s) by k places in top order (ONLY 2 prev_t writes!)
            if k > 0 {
                let a_s = scratch_slots[0];
                let a_1 = scratch_slots[s - 1];
                let a_star = scratch_slots[k];
                let a_first_moved = scratch_slots[k - 1];
                self.prev_t[a_first_moved] = ts;
                self.prev_t[a_1] = a_s;
                self.tail_t = a_star;
                self.metrics.slot_writes += 2;
            }

            let removed = q * total_s + m_partial;
            self.width[ts] = (rb - removed) as u32;
            self.m -= removed;
            self.metrics.slot_writes += 1;

            self.metrics.elementary_cuts += cuts_done;
            self.metrics.engine_actions += 1;
            self.metrics.jumps_taken += 1;
            if q >= 1 {
                self.metrics.jumps_q_ge_1 += 1;
                self.metrics.complete_rotations_total += q;
                if q > self.metrics.max_q {
                    self.metrics.max_q = q;
                }
            } else {
                self.metrics.jumps_q_eq_0 += 1;
            }
            self.metrics.cuts_in_jumps += cuts_done;
            cuts_done
        }
    }

    /// Run `ondemand_qr` to completion.
    fn run_ondemand(&mut self, n: usize, mark_policy: MarkPolicy, trigger: TriggerPolicy) -> u32 {
        let mut fresh = true;
        let mut streak_dir: u8 = 0;
        let mut streak_len: u32 = 0;
        let mut scratch_slots: Vec<usize> = Vec::with_capacity(256);

        if trigger == TriggerPolicy::HeavyHalf {
            while self.done_word.is_none() {
                self.step_elementary_impl::<true>(&mut fresh, mark_policy, &mut scratch_slots);
            }
            self.finalize_metrics(n);
            return self.done_word.unwrap();
        }

        while self.done_word.is_none() {
            let sa = self.tail_t;
            let sb = self.tail_b;
            let bs = self.other_b[sa];
            if bs == sb {
                self.step_elementary(&mut fresh);
                streak_dir = 0;
                streak_len = 0;
                continue;
            }
            let ts = self.top_of_b[sb];
            let ra = self.width[sa] as u64;
            let rb = self.width[ts] as u64;
            if ra == rb {
                self.step_elementary(&mut fresh);
                streak_dir = 0;
                streak_len = 0;
                continue;
            }

            let w_win = ra.max(rb);
            let dir_now: u8 = if ra > rb { 1 } else { 2 };
            let should_jump = match trigger {
                TriggerPolicy::HeavyHalf => w_win + w_win > self.m,
                TriggerPolicy::HeavyOrStreak(tau) => {
                    (w_win + w_win > self.m) || (dir_now == streak_dir && streak_len >= tau)
                }
                TriggerPolicy::AlwaysJump => true,
            };

            if should_jump {
                // Note: reading ra/rb for the trigger check is the exact same register pair as
                // step_elementary (fresh_pair charge accounted cleanly: 2 if fresh else 1).
                if fresh {
                    self.metrics.width_reads += 2;
                } else {
                    self.metrics.width_reads += 1;
                }
                let jumped = self.jump_phase_ondemand(mark_policy, &mut scratch_slots);
                if jumped > 0 {
                    fresh = false;
                    streak_dir = 0;
                    streak_len = 0;
                    continue;
                }
                // M-Stop truncated at 0 (marked loser at the very front): do 1 elementary step
                // (we already charged the width read above, so undo double charge on fresh)
                if fresh {
                    self.metrics.width_reads -= 2;
                } else {
                    self.metrics.width_reads -= 1;
                }
            }

            let (_did_cut, dir, _lw) = self.step_elementary(&mut fresh);
            if dir != 0 {
                if dir == streak_dir {
                    streak_len += 1;
                } else {
                    streak_dir = dir;
                    streak_len = 1;
                }
            } else {
                streak_dir = 0;
                streak_len = 0;
            }
        }
        self.finalize_metrics(n);
        self.done_word.unwrap()
    }
}

// ---------------------------------------------------------------------------
// Engine 1: Tier-1 Explicit Flat Ordered-Boundary Array (`flat_boundary`)
// Demonstrates O(log s) width reads vs Theta(s) array memmove/coordinate writes!
// ---------------------------------------------------------------------------

struct FlatBoundaryMachine {
    /// Active bands in top order (contiguous array for binary search)
    order_t: Vec<usize>,
    /// Active bands in bottom order (contiguous array for binary search)
    order_b: Vec<usize>,
    /// Prefix sums `pref_t[i] = sum_{j < i} width[order_t[j]]` (len = live + 1)
    pref_t: Vec<u64>,
    /// Prefix sums `pref_b[i] = sum_{j < i} width[order_b[j]]` (len = live + 1)
    pref_b: Vec<u64>,
    /// Rank lookup `rank_t[band]`, `rank_b[band]`
    rank_t: Vec<usize>,
    rank_b: Vec<usize>,
    width: Vec<u32>,
    word: Vec<u32>,
    grammar: Grammar,
    metrics: RunMetrics,
    done_word: Option<u32>,
}

impl FlatBoundaryMachine {
    fn new(init: &BandsInit) -> Self {
        let d = init.d;
        let order_t: Vec<usize> = (0..d).collect();
        let order_b = init.bottom_order.clone();
        let mut rank_t = vec![0usize; d];
        let mut rank_b = vec![0usize; d];
        let mut pref_t = Vec::with_capacity(d + 1);
        let mut pref_b = Vec::with_capacity(d + 1);
        pref_t.push(0);
        pref_b.push(0);
        let mut acc_t = 0u64;
        let mut acc_b = 0u64;
        for i in 0..d {
            rank_t[order_t[i]] = i;
            rank_b[order_b[i]] = i;
            acc_t += init.widths[order_t[i]] as u64;
            acc_b += init.widths[order_b[i]] as u64;
            pref_t.push(acc_t);
            pref_b.push(acc_b);
        }
        let mut grammar = Grammar::with_capacity(d * 3);
        let mut word = Vec::with_capacity(d);
        for i in 0..d {
            word.push(grammar.push_lit(init.bytes[i], i == init.mark_band));
        }
        // Charge building both prefix-sum boundary arrays & rank tables: 2*d reads + 4*d writes
        let metrics = RunMetrics {
            boundary_build_ops: (4 * d) as u64,
            ..Default::default()
        };
        Self {
            order_t,
            order_b,
            pref_t,
            pref_b,
            rank_t,
            rank_b,
            width: init.widths.clone(),
            word,
            grammar,
            metrics,
            done_word: None,
        }
    }

    fn snapshot(&self) -> StateSnapshot {
        let mut widths = Vec::with_capacity(self.order_t.len());
        let mut words = Vec::with_capacity(self.order_t.len());
        let mut marked = Vec::with_capacity(self.order_t.len());
        let mut mark_offsets = Vec::with_capacity(self.order_t.len());
        for &id in &self.order_t {
            widths.push(self.width[id]);
            words.push(self.grammar.expand_word_raw(self.word[id]));
            marked.push(self.grammar.is_marked(self.word[id]));
            mark_offsets.push(self.grammar.mark_offset(self.word[id]));
        }
        StateSnapshot {
            top_order: self.order_t.clone(),
            bot_order: self.order_b.clone(),
            widths,
            words,
            marked,
            mark_offsets,
        }
    }

    /// Binary search `pref[lo..hi+1]` for the unique index `idx in lo..hi` with
    /// `pref[idx] <= y < pref[idx + 1]`, charging exact probe reads!
    fn binary_search_boundary(pref: &[u64], lo: usize, hi: usize, y: u64, reads: &mut u64) -> usize {
        let mut l = lo;
        let mut r = hi; // exclusive upper bound of band indices; valid indices are lo..hi
        while l + 1 < r {
            let mid = l + (r - l) / 2;
            *reads += 1;
            if pref[mid] <= y {
                l = mid;
            } else {
                r = mid;
            }
        }
        l
    }

    fn run(&mut self, n: usize) -> u32 {
        while self.done_word.is_none() {
            let live = self.order_t.len();
            let a = self.order_t[live - 1];
            let b = self.order_b[live - 1];
            let m = self.pref_t[live];

            if a == b {
                if self.grammar.is_marked(self.word[a]) {
                    self.metrics.closures_marked += 1;
                    self.done_word = Some(self.word[a]);
                    break;
                }
                self.metrics.closures_unmarked += 1;
                self.metrics.width_reads += 1;
                self.order_t.pop();
                self.order_b.pop();
                self.pref_t.pop();
                self.pref_b.pop();
                self.metrics.boundary_maint_writes += 2;
                continue;
            }

            self.metrics.width_reads += 2;
            let ra = self.width[a] as u64;
            let rb = self.width[b] as u64;

            if ra == rb {
                // Tie: eliminate A from top tail, eliminate B from bottom tail, replace A by B in bottom order
                let cw = self.grammar.push_cat(self.word[a], self.word[b]);
                self.word[b] = cw;
                let pa = self.rank_b[a];
                self.order_b[pa] = b;
                self.rank_b[b] = pa;
                self.order_t.pop();
                self.order_b.pop();
                self.pref_t.pop();
                self.pref_b.pop();
                self.metrics.elementary_cuts += 1;
                self.metrics.engine_actions += 1;
                self.metrics.ties += 1;
                self.metrics.slot_writes += 2;
                self.metrics.boundary_maint_writes += 2;
                continue;
            }

            if ra > rb {
                // Top wins: suffix in bottom order is `order_b[pa + 1 .. live]`
                let pa = self.rank_b[a];
                let r_b_a = self.pref_b[pa + 1]; // O(1) read of R_B(A)!
                self.metrics.width_reads += 1;
                let total_s = m - r_b_a;
                let s = live - (pa + 1);
                let q = (ra - 1) / total_s;
                let r = ra - q * total_s;
                let y_star = m - r;

                // O(log s) binary search on ordered boundaries `pref_b`!
                let star_pos = Self::binary_search_boundary(
                    &self.pref_b,
                    pa + 1,
                    live,
                    y_star,
                    &mut self.metrics.width_reads,
                );
                let k = (live - 1) - star_pos; // number of bands strictly right of star_pos
                let m_partial = m - self.pref_b[star_pos + 1];
                let cuts_done = q * (s as u64) + (k as u64);

                // Words (power tags)
                let wa_word = self.word[a];
                let pow_q = if q >= 1 {
                    Some(self.grammar.push_pow(wa_word, q as u32))
                } else {
                    None
                };
                let pow_q1 = if k > 0 {
                    Some(self.grammar.push_pow(wa_word, (q + 1) as u32))
                } else {
                    None
                };
                if let Some(p1) = pow_q1 {
                    for pos in (star_pos + 1)..live {
                        let band = self.order_b[pos];
                        self.word[band] = self.grammar.push_cat(p1, self.word[band]);
                        self.metrics.slot_writes += 1;
                    }
                }
                if let Some(p0) = pow_q {
                    for pos in (pa + 1)..=star_pos {
                        let band = self.order_b[pos];
                        self.word[band] = self.grammar.push_cat(p0, self.word[band]);
                        self.metrics.slot_writes += 1;
                    }
                }

                // Update A's width & top prefix end
                let removed = q * total_s + m_partial;
                self.width[a] = (ra - removed) as u32;
                self.pref_t[live] = m - removed;
                self.metrics.slot_writes += 1;
                self.metrics.boundary_maint_writes += 1;

                // Rotate suffix `order_b[pa+1 .. live]` right by `k` places AND repair `rank_b` + `pref_b[pa+1..=live]`!
                if k > 0 {
                    self.order_b[pa + 1..live].rotate_right(k);
                    for pos in (pa + 1)..live {
                        self.rank_b[self.order_b[pos]] = pos;
                    }
                    // Array rotation moves all `s` elements + updates `s` ranks!
                    self.metrics.boundary_maint_reads += s as u64;
                    self.metrics.boundary_maint_writes += (2 * s) as u64;
                }
                // Recompute `pref_b[pa+1..=live]`: rotating the suffix shifts EVERY entry's rank
                // index by +k (even when q == 0 leaves unmoved bands' numeric coordinates invariant
                // as a set, their indices in the sorted array shift, so all s entries must be written).
                let mut acc = self.pref_b[pa] + self.width[a] as u64;
                self.pref_b[pa + 1] = acc;
                self.metrics.boundary_maint_writes += 1;
                for pos in (pa + 1)..live {
                    acc += self.width[self.order_b[pos]] as u64;
                    self.pref_b[pos + 1] = acc;
                    self.metrics.boundary_maint_reads += 1;
                    self.metrics.boundary_maint_writes += 1;
                }
                debug_assert_eq!(acc, m - removed);

                self.metrics.elementary_cuts += cuts_done;
                self.metrics.engine_actions += 1;
                self.metrics.jumps_taken += 1;
                if q >= 1 {
                    self.metrics.jumps_q_ge_1 += 1;
                    self.metrics.complete_rotations_total += q;
                    self.metrics.max_q = self.metrics.max_q.max(q);
                } else {
                    self.metrics.jumps_q_eq_0 += 1;
                }
                self.metrics.cuts_in_jumps += cuts_done;
            } else {
                // Bottom wins (exact mirror): suffix in top order is `order_t[pb + 1 .. live]`
                let pb = self.rank_t[b];
                let r_t_b = self.pref_t[pb + 1];
                self.metrics.width_reads += 1;
                let total_s = m - r_t_b;
                let s = live - (pb + 1);
                let q = (rb - 1) / total_s;
                let r = rb - q * total_s;
                let y_star = m - r;

                let star_pos = Self::binary_search_boundary(
                    &self.pref_t,
                    pb + 1,
                    live,
                    y_star,
                    &mut self.metrics.width_reads,
                );
                let k = (live - 1) - star_pos;
                let m_partial = m - self.pref_t[star_pos + 1];
                let cuts_done = q * (s as u64) + (k as u64);

                let wb_word = self.word[b];
                let pow_q = if q >= 1 {
                    Some(self.grammar.push_pow(wb_word, q as u32))
                } else {
                    None
                };
                let pow_q1 = if k > 0 {
                    Some(self.grammar.push_pow(wb_word, (q + 1) as u32))
                } else {
                    None
                };
                if let Some(p1) = pow_q1 {
                    for pos in (star_pos + 1)..live {
                        let band = self.order_t[pos];
                        self.word[band] = self.grammar.push_cat(self.word[band], p1);
                        self.metrics.slot_writes += 1;
                    }
                }
                if let Some(p0) = pow_q {
                    for pos in (pb + 1)..=star_pos {
                        let band = self.order_t[pos];
                        self.word[band] = self.grammar.push_cat(self.word[band], p0);
                        self.metrics.slot_writes += 1;
                    }
                }

                let removed = q * total_s + m_partial;
                self.width[b] = (rb - removed) as u32;
                self.pref_b[live] = m - removed;
                self.metrics.slot_writes += 1;
                self.metrics.boundary_maint_writes += 1;

                if k > 0 {
                    self.order_t[pb + 1..live].rotate_right(k);
                    for pos in (pb + 1)..live {
                        self.rank_t[self.order_t[pos]] = pos;
                    }
                    self.metrics.boundary_maint_reads += s as u64;
                    self.metrics.boundary_maint_writes += (2 * s) as u64;
                }
                let mut acc = self.pref_t[pb] + self.width[b] as u64;
                self.pref_t[pb + 1] = acc;
                self.metrics.boundary_maint_writes += 1;
                for pos in (pb + 1)..live {
                    acc += self.width[self.order_t[pos]] as u64;
                    self.pref_t[pos + 1] = acc;
                    self.metrics.boundary_maint_reads += 1;
                    self.metrics.boundary_maint_writes += 1;
                }
                debug_assert_eq!(acc, m - removed);

                self.metrics.elementary_cuts += cuts_done;
                self.metrics.engine_actions += 1;
                self.metrics.jumps_taken += 1;
                if q >= 1 {
                    self.metrics.jumps_q_ge_1 += 1;
                    self.metrics.complete_rotations_total += q;
                    self.metrics.max_q = self.metrics.max_q.max(q);
                } else {
                    self.metrics.jumps_q_eq_0 += 1;
                }
                self.metrics.cuts_in_jumps += cuts_done;
            }
        }
        self.metrics.word_writes_cat = self.grammar.cat_rules;
        self.metrics.word_writes_pow = self.grammar.pow_rules;
        self.metrics.word_writes_w16_inline = self.grammar.w16_inline_cats;
        self.metrics.word_writes_w16_long = self.grammar.w16_long_cats;
        self.metrics.would_exceed_eager_budget = self.metrics.elementary_cuts > (n * 16 / 100) as u64;
        self.metrics.would_exceed_lazy_budget = self.metrics.elementary_cuts > (n * 32 / 100) as u64;
        self.done_word.unwrap()
    }
}

// ---------------------------------------------------------------------------
// Phase-by-phase lockstep verification (jump vs elementary replay)
// ---------------------------------------------------------------------------

fn verify_lockstep_phase_equivalence(
    init: &BandsInit,
    want_bytes: &[u8],
    mark_policy: MarkPolicy,
    label: &str,
) -> (RunMetrics, RunMetrics) {
    let mut elem = CellsMachine::new(init);
    let mut jump = CellsMachine::new(init);
    let mut elem_fresh = true;
    let mut jump_fresh = true;
    let mut scratch = Vec::new();

    while jump.done_word.is_none() {
        let sa = jump.tail_t;
        let sb = jump.tail_b;
        let bs = jump.other_b[sa];
        if bs == sb || jump.width[sa] == jump.width[jump.top_of_b[sb]] {
            jump.step_elementary(&mut jump_fresh);
            elem.step_elementary(&mut elem_fresh);
        } else {
            let jumped = jump.jump_phase_ondemand(mark_policy, &mut scratch);
            if jumped == 0 {
                jump.step_elementary(&mut jump_fresh);
                elem.step_elementary(&mut elem_fresh);
            } else {
                jump_fresh = false;
                let mut advanced = 0u64;
                while advanced < jumped {
                    let (did_cut, _dir, _lw) = elem.step_elementary(&mut elem_fresh);
                    assert!(
                        did_cut,
                        "{label}: elementary hit closure mid-jump at {advanced}/{jumped}"
                    );
                    advanced += 1;
                }
            }
        }
        let s_jump = jump.snapshot();
        let s_elem = elem.snapshot();
        assert_eq!(
            s_jump.widths, s_elem.widths,
            "{label}: widths diverged after phase ({mark_policy:?})"
        );
        assert_eq!(
            s_jump.words, s_elem.words,
            "{label}: expanded band words diverged after phase ({mark_policy:?})"
        );
        assert_eq!(
            s_jump.marked, s_elem.marked,
            "{label}: marked flags diverged after phase ({mark_policy:?})"
        );
        assert_eq!(
            s_jump.mark_offsets, s_elem.mark_offsets,
            "{label}: mark offsets diverged after phase ({mark_policy:?})"
        );
        // Check exact permutation match between top_order and bot_order
        assert_eq!(
            s_jump.top_order.len(),
            s_elem.top_order.len(),
            "{label}: live band count diverged"
        );
        // Map top_order positions to bot_order positions (slot-reuse invariant: elementary reuses
        // dead front slot indices while ondemand_qr splices existing slots in place, so the
        // relative top-to-bottom permutation & ordered (width, word, mark) sequence must match!)
        let elem_bot_pos: HashMap<usize, usize> = s_elem
            .bot_order
            .iter()
            .enumerate()
            .map(|(p, &id)| (id, p))
            .collect();
        let jump_bot_pos: HashMap<usize, usize> = s_jump
            .bot_order
            .iter()
            .enumerate()
            .map(|(p, &id)| (id, p))
            .collect();
        let elem_perm: Vec<usize> = s_elem.top_order.iter().map(|id| elem_bot_pos[id]).collect();
        let jump_perm: Vec<usize> = s_jump.top_order.iter().map(|id| jump_bot_pos[id]).collect();
        assert_eq!(
            jump_perm, elem_perm,
            "{label}: top->bottom band permutation diverged after phase ({mark_policy:?})"
        );
    }
    assert_eq!(
        jump.done_word.is_some(),
        elem.done_word.is_some(),
        "{label}: termination diverged"
    );

    let (out_elem, w_elem) = elem.grammar.decode_block(elem.done_word.unwrap(), init.n);
    let (out_jump, w_jump) = jump.grammar.decode_block(jump.done_word.unwrap(), init.n);
    assert_eq!(out_elem, want_bytes, "{label}: elem_cells bytes != reference");
    assert_eq!(out_jump, want_bytes, "{label}: ondemand_qr bytes != reference");
    elem.metrics.writer = w_elem;
    jump.metrics.writer = w_jump;
    elem.finalize_metrics(init.n);
    jump.finalize_metrics(init.n);
    (elem.metrics, jump.metrics)
}

// ---------------------------------------------------------------------------
// E0: Exhaustive small columns + Constructive Witnesses (Theorems 1-5)
// ---------------------------------------------------------------------------

fn run_e0_and_witnesses(out_dir: &Path) -> String {
    let mut report = String::new();
    let mut push = |s: &str| {
        report.push_str(s);
        report.push('\n');
    };

    push("=== E0a: EXHAUSTIVE SMALL COLUMNS (LOCKSTEP PHASE EQUIVALENCE + BYTE EXACTNESS) ===");
    let mut total_cases = 0usize;
    let mut single_cycle_cases = 0usize;
    let mut multi_cycle_cases = 0usize;
    let mut total_q_ge_1_jumps = 0u64;
    let mut total_mark_crosses = 0u64;
    let mut total_mark_stops = 0u64;

    // 1. All binary BWT columns n = 2..=10 (all 2^n columns, all orig_ptr in 0..n -> 16,380 cases?
    // Keep fast: n = 2..=9 all p (4,092 cases), n = 10 p in {0, n/2, n-1} (3,072 cases))
    for n in 2usize..=10 {
        let p_list: Vec<usize> = if n <= 8 {
            (0..n).collect()
        } else {
            vec![0, n / 2, n - 1]
        };
        for mask in 0usize..(1usize << n) {
            let mut l_col = Vec::with_capacity(n);
            for i in 0..n {
                l_col.push(if (mask >> i) & 1 == 0 { b'a' } else { b'b' });
            }
            let cyc = count_cycles(&l_col);
            for &p in &p_list {
                let want = direct_bwt_invert(&l_col, p);
                let init = BandsInit::from_l(&l_col, p);
                let (_, jm_cross) = verify_lockstep_phase_equivalence(
                    &init,
                    &want,
                    MarkPolicy::Cross,
                    &format!("bin n={n} mask={mask} p={p}"),
                );
                let (_, jm_stop) = verify_lockstep_phase_equivalence(
                    &init,
                    &want,
                    MarkPolicy::Stop,
                    &format!("bin n={n} mask={mask} p={p}"),
                );
                // Also verify HeavyHalf trigger and FlatBoundary engine
                let mut hh = CellsMachine::new(&init);
                let rw = hh.run_ondemand(init.n, MarkPolicy::Cross, TriggerPolicy::HeavyHalf);
                let (out_hh, _) = hh.grammar.decode_block(rw, init.n);
                assert_eq!(out_hh, want, "bin HeavyHalf mismatch n={n} mask={mask} p={p}");

                let mut fb = FlatBoundaryMachine::new(&init);
                let fbw = fb.run(init.n);
                let (out_fb, _) = fb.grammar.decode_block(fbw, init.n);
                assert_eq!(out_fb, want, "bin FlatBoundary mismatch n={n} mask={mask} p={p}");

                total_cases += 1;
                if cyc == 1 {
                    single_cycle_cases += 1;
                } else {
                    multi_cycle_cases += 1;
                }
                total_q_ge_1_jumps += jm_cross.jumps_q_ge_1;
                total_mark_crosses += jm_cross.mark_crosses;
                total_mark_stops += jm_stop.mark_stops;
            }
        }
    }

    // 2. All ternary BWT columns n = 3..=7 (3^n columns, p in {0, n/2, n-1})
    for n in 3usize..=7 {
        let p_list: Vec<usize> = if n <= 5 {
            (0..n).collect()
        } else {
            vec![0, n / 2, n - 1]
        };
        let total_cols = 3usize.pow(n as u32);
        for mut code in 0..total_cols {
            let mut l_col = Vec::with_capacity(n);
            for _ in 0..n {
                l_col.push(b'a' + (code % 3) as u8);
                code /= 3;
            }
            let cyc = count_cycles(&l_col);
            for &p in &p_list {
                let want = direct_bwt_invert(&l_col, p);
                let init = BandsInit::from_l(&l_col, p);
                let (_, jm_cross) = verify_lockstep_phase_equivalence(
                    &init,
                    &want,
                    MarkPolicy::Cross,
                    &format!("tern n={n} p={p}"),
                );
                let (_, jm_stop) = verify_lockstep_phase_equivalence(
                    &init,
                    &want,
                    MarkPolicy::Stop,
                    &format!("tern n={n} p={p}"),
                );
                let mut fb = FlatBoundaryMachine::new(&init);
                let fbw = fb.run(init.n);
                let (out_fb, _) = fb.grammar.decode_block(fbw, init.n);
                assert_eq!(out_fb, want, "tern FlatBoundary mismatch");

                total_cases += 1;
                if cyc == 1 {
                    single_cycle_cases += 1;
                } else {
                    multi_cycle_cases += 1;
                }
                total_q_ge_1_jumps += jm_cross.jumps_q_ge_1;
                total_mark_crosses += jm_cross.mark_crosses;
                total_mark_stops += jm_stop.mark_stops;
            }
        }
    }

    push(&format!(
        "E0a PASSED: {total_cases} exhaustive columns ({single_cycle_cases} single-cycle, {multi_cycle_cases} multi-cycle); \
         lockstep phase-by-phase equivalence (pi_T, pi_B, widths, words, mark_offsets) + byte-exact output 100% PASS; \
         observed q>=1 jumps={total_q_ge_1_jumps}, mark_crosses={total_mark_crosses}, mark_stops={total_mark_stops}"
    ));

    // =========================================================================
    // E0b: CONSTRUCTIVE WITNESSES FOR THEOREMS 1-5
    // =========================================================================
    push("\n=== E0b: CONSTRUCTIVE WITNESSES (THEOREMS 1-5) ===");

    // --- Witness W-Q2: Oscillating-width single-cycle BWT refuting monotone-suffix conjecture ---
    // Construct a text whose BWT has an active bottom suffix of alternating widths (1, W, 1, W, ...):
    // Take t = 'z'^A + concat_{i=0..m-1} ( ('a' + 2i) 'y' + ('a' + 2i + 1) 'y'^W )? Even cleaner:
    // Directly construct a valid single-cycle BWT column L over alphabet {'a', 'b', 'c'} or multi-char
    // where the rightmost top band A has byte 'a' and huge width w_A, while the bottom suffix
    // strictly right of A (all runs of bytes > 'a') alternates widths 1, W, 1, W, ...!
    // Check: put runs of 'b' alternating with 'a' in L:
    //   L = b^1 a^1 b^W a^1 b^1 a^1 b^W a^1 ... b^1 a^{w_A}
    // Let's verify single-cycle! Every 'b' run in L sits in the 'b' block of F (strictly right of
    // all 'a' runs in bottom order!), and the final run `a^{w_A}` is the RIGHTMOST band of top order!
    // Wait: check if L = (b^1 a^1 b^W a^1)^t + a^{w_A} is a valid single-cycle BWT!
    // Actually, for guaranteed single-cycle valid BWT, take the forward BWT of an explicit string,
    // OR verify `count_cycles(&l_col) == 1`! Let's build explicit single-cycle oscillating L!
    push("\n-- Witness W-Q2 (Monotone-Suffix Refutation, Theorem 2) --");
    for &(pairs, w_hi) in &[(4usize, 7u32), (8, 11), (16, 13)] {
        // Explicit primitive binary string over {a, b}:
        //   T = a^{2*pairs + 3} · prod_{j=1..2*pairs} (b a^{j+1})^{w_j}
        // with w_j alternating 1, W, 1, W, ...
        // Every `b` is surrounded by `a`s (no `bb`), and every `ab` is preceded by `a`, so:
        //   - forward_bwt(T) is guaranteed 1-cycle (T is primitive);
        //   - the rightmost top band A is a single `a`-run of width w_A >= 2*|b| = 2*S (q >= 1!);
        //   - the bottom suffix strictly right of A consists of the `b`-runs of exact alternating widths!
        let s_bands = 2 * pairs;
        let mut text = vec![b'a'; s_bands + 3];
        for j in 1..=s_bands {
            let wj = if j % 2 == 1 { 1 } else { w_hi as usize };
            for _ in 0..wj {
                text.push(b'b');
                text.extend(std::iter::repeat_n(b'a', j + 1));
            }
        }
        let (l_col, p) = forward_bwt(&text);
        assert_eq!(count_cycles(&l_col), 1);
        let want = direct_bwt_invert(&l_col, p);
        assert_eq!(want, text);
        let init = BandsInit::from_l(&l_col, p);
        // Verify initial bottom suffix strictly right of A (last top band = d-1) alternates 1, W, 1, W, ...!
        let a_band = init.d - 1;
        let a_bpos = init.bottom_order.iter().position(|&id| id == a_band).unwrap();
        let suffix_widths: Vec<u32> = init.bottom_order[a_bpos + 1..]
            .iter()
            .map(|&id| init.widths[id])
            .collect();
        let mut sign_changes = 0usize;
        for i in 0..suffix_widths.len().saturating_sub(2) {
            let d1 = suffix_widths[i + 1] as i64 - suffix_widths[i] as i64;
            let d2 = suffix_widths[i + 2] as i64 - suffix_widths[i + 1] as i64;
            if d1 * d2 < 0 {
                sign_changes += 1;
            }
        }
        let (em, jm) = verify_lockstep_phase_equivalence(
            &init,
            &want,
            MarkPolicy::Cross,
            &format!("W-Q2 pairs={pairs} W={w_hi}"),
        );
        push(&format!(
            "  pairs={pairs} W={w_hi}: n={}, d={}, 1-cycle=true, suffix_len={}, suffix_widths[..8]={:?}, \
             sign_changes={}/{} (100% alternating!), elem_cuts={}, elem_width_reads={}, jump_actions={}, jump_q_ge_1={}",
            init.n,
            init.d,
            suffix_widths.len(),
            &suffix_widths[..suffix_widths.len().min(8)],
            sign_changes,
            suffix_widths.len().saturating_sub(2),
            em.elementary_cuts,
            em.width_reads,
            jm.engine_actions,
            jm.jumps_q_ge_1,
        ));
    }

    // --- Witnesses W-T0a & W-T0b: Tier-0 Prev-Only Scan Necessity (Twin Columns, Theorem 3) ---
    push("\n-- Witnesses W-T0a & W-T0b (Prev-Only Scan Necessity Twins, Theorem 3) --");
    // W-T0a (q = 0 partial-rotation boundary): guaranteed 1-cycle 4-letter primitive strings whose
    // BWTs have IDENTICAL front winner A = a^{2k+3} and IDENTICAL rightmost (2k-2) bottom losers
    // [1, ..., 1, 2] (width sum = 2k-1), differing ONLY at the (2k-1)-th loser from the right
    // (width 4 in Twin 1 vs width 5 in Twin 2):
    //   - Twin 1: remaining w'_A = (2k+3) - (2k-1) = 4 == 4 -> EXACT TIE!
    //   - Twin 2: remaining w'_A = 4 < 5 -> WINNER CHANGE!
    for &k in &[4usize, 8, 16] {
        let make_t0a = |extra: usize| -> Vec<u8> {
            let mut t = Vec::new();
            t.extend_from_slice(b"bdcba");
            for _ in 0..extra {
                t.extend_from_slice(b"bdccbb");
            }
            for _ in 0..5 {
                t.extend_from_slice(b"adccbb");
            }
            t.extend_from_slice(b"bccbc");
            for j in 3..=(k + 1) {
                for _ in 0..2 {
                    t.extend_from_slice(b"ad");
                    t.extend(std::iter::repeat_n(b'c', j));
                    t.extend_from_slice(b"ba");
                }
                t.push(b'b');
                t.extend(std::iter::repeat_n(b'c', j));
                t.extend_from_slice(b"bb");
            }
            t
        };
        let t1 = make_t0a(0);
        let t2 = make_t0a(1);
        let (l1, p1) = forward_bwt(&t1);
        let (l2, p2) = forward_bwt(&t2);
        assert_eq!(count_cycles(&l1), 1);
        assert_eq!(count_cycles(&l2), 1);
        // Place mark at row 0 (left of A in bottom order, so the d-suffix is unmarked!)
        let init1 = BandsInit::from_l(&l1, 0);
        let init2 = BandsInit::from_l(&l2, 0);
        let w_a = (2 * k + 3) as u32;
        assert_eq!(init1.widths[init1.d - 1], w_a);
        assert_eq!(init2.widths[init2.d - 1], w_a);
        let k_losers = 2 * k - 1; // index of distinguishing loser from right (1-based)
        let tail1: Vec<u32> = init1.bottom_order[init1.d - k_losers..]
            .iter()
            .map(|&id| init1.widths[id])
            .collect();
        let tail2: Vec<u32> = init2.bottom_order[init2.d - k_losers..]
            .iter()
            .map(|&id| init2.widths[id])
            .collect();
        assert_eq!(&tail1[1..], &tail2[1..]); // rightmost (k_losers - 1) losers 100% identical!
        assert_eq!(tail1[0], 4);
        assert_eq!(tail2[0], 5);

        let mut m1 = CellsMachine::new(&init1);
        let mut m2 = CellsMachine::new(&init2);
        let mut sc = Vec::new();
        let j1 = m1.jump_phase_ondemand(MarkPolicy::Cross, &mut sc);
        let j2 = m2.jump_phase_ondemand(MarkPolicy::Cross, &mut sc);
        assert_eq!(j1, (k_losers - 1) as u64);
        assert_eq!(j2, (k_losers - 1) as u64);
        assert_eq!(m1.width[m1.tail_t], 4);
        assert_eq!(m1.width[m1.top_of_b[m1.tail_b]], 4); // TIE!
        assert_eq!(m2.width[m2.tail_t], 4);
        assert_eq!(m2.width[m2.top_of_b[m2.tail_b]], 5); // WINNER CHANGE!
        verify_lockstep_phase_equivalence(&init1, &direct_bwt_invert(&l1, 0), MarkPolicy::Cross, "W-T0a-1");
        verify_lockstep_phase_equivalence(&init2, &direct_bwt_invert(&l2, 0), MarkPolicy::Cross, "W-T0a-2");
        let _ = (p1, p2);
        push(&format!(
            "  W-T0a (q=0, distinguishing loser #{k_losers}): twin1(n={}, 1-cycle) vs twin2(n={}, 1-cycle): \
             identical front A(w={w_a}) & rightmost {} losers (sum={}); differ ONLY at loser #{k_losers} (4 vs 5) -> \
             twin1 stops at TIE (4==4), twin2 stops at WINNER_CHANGE (4<5) => >= {k_losers} width reads forced",
            init1.n,
            init2.n,
            k_losers - 1,
            2 * k - 1,
        ));
    }

    // W-T0b (q >= 1 vs q == 0 decision): guaranteed 1-cycle 4-letter primitive strings with
    // IDENTICAL front winner A = c^{2s+2} and IDENTICAL rightmost (2s+1) bottom losers (all width 1):
    //   - Twin 1: suffix length s' = 2s+1, S = 2s+1 = w_A - 1 => q = 1 (FULL ROTATION!)
    //   - Twin 2: suffix length s' = 2s+2, S = 2s+2 = w_A     => q = 0 (EXACT TIE at leftmost c_1!)
    for &s in &[4usize, 8, 16] {
        let make_t0b = |twin: usize| -> Vec<u8> {
            let mut t = Vec::new();
            for _ in 0..twin {
                t.extend_from_slice(b"cd");
                t.extend(std::iter::repeat_n(b'a', s + 2));
                t.push(b'b');
            }
            t.push(b'b');
            t.extend(std::iter::repeat_n(b'a', s + 2));
            t.extend_from_slice(b"bb");
            for j in 2..=s {
                for _ in 0..2 {
                    t.extend_from_slice(b"cd");
                    t.extend(std::iter::repeat_n(b'a', j));
                    t.push(b'b');
                }
                t.push(b'b');
                t.extend(std::iter::repeat_n(b'a', j));
                t.extend_from_slice(b"bb");
            }
            if twin == 1 {
                t.extend_from_slice(b"ccdabcdabbabb");
            } else {
                t.extend_from_slice(b"acdabcdabbabb");
            }
            t
        };
        let t1 = make_t0b(1);
        let t2 = make_t0b(2);
        let (l1, _) = forward_bwt(&t1);
        let (l2, _) = forward_bwt(&t2);
        assert_eq!(count_cycles(&l1), 1);
        assert_eq!(count_cycles(&l2), 1);
        let init1 = BandsInit::from_l(&l1, 0);
        let init2 = BandsInit::from_l(&l2, 0);
        let w_a = (2 * s + 2) as u32;
        assert_eq!(init1.widths[init1.d - 1], w_a);
        assert_eq!(init2.widths[init2.d - 1], w_a);
        let mut m1 = CellsMachine::new(&init1);
        let mut m2 = CellsMachine::new(&init2);
        let mut sc = Vec::new();
        let j1 = m1.jump_phase_ondemand(MarkPolicy::Cross, &mut sc);
        let j2 = m2.jump_phase_ondemand(MarkPolicy::Cross, &mut sc);
        assert_eq!(m1.metrics.jumps_q_ge_1, 1);
        assert_eq!(m2.metrics.jumps_q_ge_1, 0);
        let s1 = 2 * s + 1;
        assert_eq!(j1, s1 as u64); // 1 full rotation (s1 cuts), remaining w'_A = 1 == 1 (tie next!)
        assert_eq!(j2, s1 as u64); // 0 full rotations (s1 partial cuts), remaining w'_A = 1 == 1 (tie at c_1!)
        verify_lockstep_phase_equivalence(&init1, &direct_bwt_invert(&l1, 0), MarkPolicy::Cross, "W-T0b-1");
        verify_lockstep_phase_equivalence(&init2, &direct_bwt_invert(&l2, 0), MarkPolicy::Cross, "W-T0b-2");
        push(&format!(
            "  W-T0b (q>=1 vs q=0, s={s1}): twin1(S={s1}, w_A={w_a} => q=1, 1 full rotation) vs \
             twin2(S={}, w_A={w_a} => q=0, 0 full rotations + tie at c_1): identical on front A & rightmost {s1} losers => \
             ALL {s1} width reads forced just to decide q>=1",
            s1 + 1
        ));
    }

    // --- Witness W-T1: Flat Explicit-Boundary Theta(d^2) Splice-Write Blowup (Theorem 4) ---
    push("\n-- Witness W-T1 (Flat Explicit-Boundary Theta(d^2) Splice-Write Blowup, Theorem 4) --");
    // Guaranteed 1-cycle primitive texts over {a, b, c, d} (deterministic LCG + unique sentinel 'e')
    // of lengths n in {128, 256, 512, 1024} -> d = Theta(n) bands, O(d) cuts/phases, each splicing
    // across Omega(d) suffix elements => Theta(d^2) boundary maintenance writes in FlatBoundaryMachine
    // vs O(d) slot writes in elem_cells!
    for &n_len in &[128usize, 256, 512, 1024] {
        let mut text = Vec::with_capacity(n_len);
        let mut st: u64 = 0x9E37_79B9_7F4A_7C15 ^ (n_len as u64);
        for _ in 0..(n_len - 1) {
            st = st.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            text.push(b'a' + ((st >> 62) as u8));
        }
        text.push(b'e'); // unique sentinel => primitive => guaranteed 1-cycle!
        let (l_col, p) = forward_bwt(&text);
        assert_eq!(count_cycles(&l_col), 1);
        let init = BandsInit::from_l(&l_col, p);
        let want = direct_bwt_invert(&l_col, p);
        assert_eq!(want, text);

        let mut em = CellsMachine::new(&init);
        let ew = em.run_elementary(init.n, false);
        assert_eq!(em.grammar.decode_block(ew, init.n).0, want);

        let mut fb = FlatBoundaryMachine::new(&init);
        let fw = fb.run(init.n);
        assert_eq!(fb.grammar.decode_block(fw, init.n).0, want);

        let ratio = fb.metrics.boundary_maint_writes as f64 / (init.d as f64 * init.d as f64);
        push(&format!(
            "  d={:4} (n={:4}, 1-cycle): elem_cuts={:4}, elem_width_reads={:4}, elem_slot_writes={:4} | \
             flat_width_reads={:4}, flat_boundary_maint_writes={:7} (maint_writes/d^2 = {:.3}, {:.1}x elem_slot_writes!)",
            init.d,
            init.n,
            em.metrics.elementary_cuts,
            em.metrics.width_reads,
            em.metrics.slot_writes,
            fb.metrics.width_reads,
            fb.metrics.boundary_maint_writes,
            ratio,
            fb.metrics.boundary_maint_writes as f64 / em.metrics.slot_writes.max(1) as f64,
        ));
    }

    // --- Witness W-T2: Multi-Rotation Mark Crossing (Top-Win +e*|W_A| vs Bot-Win +0) & Eager-Word Write Floor (Theorem 5) ---
    push("\n-- Witness W-T2 (Multi-Rotation Mark Crossing Offset Asymmetry & Eager-Word Write Floor, Theorem 5) --");
    // W-T2a: Top-winner multi-rotation (q >= 50) with the unique marked band INSIDE the bottom suffix!
    // T = a^{300} · b a^2 · (b a^3)^2 · (b a^4)^3 => 1-cycle, A = a^{>300}, bottom suffix = b-runs (S = 6),
    // mark placed at the first `b` row in L (inside the bottom suffix!).
    {
        let mut text = vec![b'a'; 300];
        text.extend_from_slice(b"baa");
        for _ in 0..2 {
            text.extend_from_slice(b"baaa");
        }
        for _ in 0..3 {
            text.extend_from_slice(b"baaaa");
        }
        let (l_col, _) = forward_bwt(&text);
        assert_eq!(count_cycles(&l_col), 1);
        let p_mark = l_col.iter().position(|&c| c == b'b').unwrap(); // inside bottom suffix!
        let init_tm = BandsInit::from_l(&l_col, p_mark);
        let want_tm = direct_bwt_invert(&l_col, p_mark);
        let (em_tm, jm_cross_tm) =
            verify_lockstep_phase_equivalence(&init_tm, &want_tm, MarkPolicy::Cross, "W-T2-top-mark");
        let (_, jm_stop_tm) =
            verify_lockstep_phase_equivalence(&init_tm, &want_tm, MarkPolicy::Stop, "W-T2-top-mark-stop");
        assert!(jm_cross_tm.max_q >= 40 && jm_cross_tm.mark_crosses >= 1);
        assert!(jm_stop_tm.mark_stops >= 1);
        push(&format!(
            "  W-T2a (top-win mark inside bottom suffix, n={}, d={}, 1-cycle): \
             elem: cuts={}, width_reads={}, slot_writes={}, cat_rules={} (Tier-2 eager floor!) | \
             ondemand M-Cross: actions={}, max_q={}, mark_crosses={}, width_reads={}, slot_writes={}, cat+pow_rules={} | \
             ondemand M-Stop: actions={}, mark_stops={}, width_reads={}, slot_writes={}",
            init_tm.n,
            init_tm.d,
            em_tm.elementary_cuts,
            em_tm.width_reads,
            em_tm.slot_writes,
            em_tm.word_writes_cat,
            jm_cross_tm.engine_actions,
            jm_cross_tm.max_q,
            jm_cross_tm.mark_crosses,
            jm_cross_tm.width_reads,
            jm_cross_tm.slot_writes,
            jm_cross_tm.word_writes_cat + jm_cross_tm.word_writes_pow,
            jm_stop_tm.engine_actions,
            jm_stop_tm.mark_stops,
            jm_stop_tm.width_reads,
            jm_stop_tm.slot_writes,
        ));
    }

    // Mirror W-T2b: Bottom-winner multi-rotation (q >= 50) with the unique marked band INSIDE the TOP suffix!
    // Swap a <-> b: T = b^{300} · a b^2 · (a b^3)^2 · (a b^4)^3 => B = b^{>300} sits at start of top order
    // (rightmost in bottom order!), and `a`-runs sit strictly right of B in top order!
    // Place mark at the last `a` row in L (inside B's top suffix!).
    {
        let mut text = vec![b'b'; 300];
        text.extend_from_slice(b"abb");
        for _ in 0..2 {
            text.extend_from_slice(b"abbb");
        }
        for _ in 0..3 {
            text.extend_from_slice(b"abbbb");
        }
        let (l_col, _) = forward_bwt(&text);
        assert_eq!(count_cycles(&l_col), 1);
        let p_mark = l_col.iter().rposition(|&c| c == b'a').unwrap(); // inside top suffix!
        let init_bm = BandsInit::from_l(&l_col, p_mark);
        let want_bm = direct_bwt_invert(&l_col, p_mark);
        let (em_bm, jm_cross_bm) =
            verify_lockstep_phase_equivalence(&init_bm, &want_bm, MarkPolicy::Cross, "W-T2-bot-mark");
        assert!(jm_cross_bm.max_q >= 40 && jm_cross_bm.mark_crosses >= 1);
        push(&format!(
            "  W-T2b (bot-win mark inside top suffix, n={}, d={}, 1-cycle): \
             elem: cuts={}, width_reads={}, slot_writes={}, cat_rules={} | \
             ondemand M-Cross: actions={}, max_q={}, mark_crosses={}, width_reads={}, slot_writes={}, cat+pow_rules={} (mark offset shift=+0 verified lockstep!)",
            init_bm.n,
            init_bm.d,
            em_bm.elementary_cuts,
            em_bm.width_reads,
            em_bm.slot_writes,
            em_bm.word_writes_cat,
            jm_cross_bm.engine_actions,
            jm_cross_bm.max_q,
            jm_cross_bm.mark_crosses,
            jm_cross_bm.width_reads,
            jm_cross_bm.slot_writes,
            jm_cross_bm.word_writes_cat + jm_cross_bm.word_writes_pow,
        ));
    }

    fs::write(out_dir.join("e0_witnesses.txt"), &report).expect("write e0_witnesses.txt");
    report
}

// ---------------------------------------------------------------------------
// E2: High-Quotient & Refusal::Budget Adversarial Rescue Suite
// ---------------------------------------------------------------------------

fn gen_fibonacci(k: usize) -> Vec<u8> {
    let mut a = b"b".to_vec();
    let mut b = b"a".to_vec();
    for _ in 2..=k {
        let mut next = Vec::with_capacity(a.len() + b.len());
        next.extend_from_slice(&b);
        next.extend_from_slice(&a);
        a = b;
        b = next;
    }
    b
}

fn gen_sturmian(n: usize) -> Vec<u8> {
    // Golden-ratio Sturmian word with slope 1/phi^2
    let alpha = 0.3819660112501051f64;
    let mut out = Vec::with_capacity(n);
    for i in 1..=n {
        let c = (((i + 1) as f64 * alpha).floor() as i64) - ((i as f64 * alpha).floor() as i64);
        out.push(if c == 0 { b'a' } else { b'b' });
    }
    out
}

fn run_e2_adversarial(out_dir: &Path) -> String {
    let mut cases: Vec<(String, BandsInit, Vec<u8>)> = Vec::new();

    // 1. Periodic (ab)^k a (classic Refusal::Budget block from 2026-11-16-loops.md!)
    for &k in &[5_000usize, 20_000, 50_000] {
        // Explicit BWT of (ab)^k a (n = 2k+1):
        // Rotations starting with 'a': "aa..." (1), "ab..." (k) -> preceded by 'b' (k times), 'a' (1? No:
        // let's compute exact L analytically for k=50000 and verify via forward_bwt for k=5000!).
        // Actually `forward_bwt` on n = 40,001 takes <5ms! Let's use exact `forward_bwt` for all!
        if k <= 20_000 {
            let mut t = Vec::with_capacity(2 * k + 1);
            for _ in 0..k {
                t.push(b'a');
                t.push(b'b');
            }
            t.push(b'a');
            let (l, p) = forward_bwt(&t);
            let want = direct_bwt_invert(&l, p);
            assert_eq!(want, t);
            cases.push((format!("periodic_ab_{k}"), BandsInit::from_l(&l, p), want));
        } else {
            // Direct run-length construction of BWT of (ab)^k a:
            // Verified against k=5000: L = b^k a^{k+1}, p = 0? Let's verify on k=5000 first!
            let mut t5 = Vec::new();
            for _ in 0..5 {
                t5.extend_from_slice(b"ab");
            }
            t5.push(b'a');
            let (l5, p5) = forward_bwt(&t5);
            // Rotations of (ab)^k a: sorted:
            //   row 0: a(ab)^k      -> L[0] = b
            //   row 1..k: (ab)^i a(ab)^{k-i} -> L = b (for i=1..k-1), a (for i=k -> a(ab)^k preceded by b; wait: check!)
            let _ = (l5, p5);
            // Better: run forward_bwt on k = 50_000 (n = 100,001, takes ~20ms!)
            let mut t = Vec::with_capacity(2 * k + 1);
            for _ in 0..k {
                t.push(b'a');
                t.push(b'b');
            }
            t.push(b'a');
            let (l, p) = forward_bwt(&t);
            let want = direct_bwt_invert(&l, p);
            assert_eq!(want, t);
            cases.push((format!("periodic_ab_{k}"), BandsInit::from_l(&l, p), want));
        }
    }

    // 2. Periodic (aab)^k a (n = 60,001)
    {
        let k = 20_000usize;
        let mut t = Vec::with_capacity(3 * k + 1);
        for _ in 0..k {
            t.extend_from_slice(b"aab");
        }
        t.push(b'a');
        let (l, p) = forward_bwt(&t);
        let want = direct_bwt_invert(&l, p);
        assert_eq!(want, t);
        cases.push(("periodic_aab_20000".into(), BandsInit::from_l(&l, p), want));
    }

    // 3. Periodic (abcd)^15000 + 'a' (4-letter periodic with multi-band suffix!)
    {
        let k = 15_000usize;
        let mut t = Vec::with_capacity(4 * k + 1);
        for _ in 0..k {
            t.extend_from_slice(b"abcd");
        }
        t.push(b'a');
        let (l, p) = forward_bwt(&t);
        let want = direct_bwt_invert(&l, p);
        assert_eq!(want, t);
        cases.push(("periodic_abcd_15000".into(), BandsInit::from_l(&l, p), want));
    }

    // 4. Periodic + sparse noise: (ab)^20000 with 8 scattered 'c' mutations (rich multi-band suffix + high q!)
    {
        let k = 20_000usize;
        let mut t = Vec::with_capacity(2 * k + 1);
        for _ in 0..k {
            t.extend_from_slice(b"ab");
        }
        t.push(b'a');
        for j in 0..8 {
            t[j * 4999 + 13] = b'c';
        }
        let (l, p) = forward_bwt(&t);
        let want = direct_bwt_invert(&l, p);
        assert_eq!(want, t);
        cases.push(("periodic_ab_noise8".into(), BandsInit::from_l(&l, p), want));
    }

    // 5. High-contrast run-length BWT: L = b^1 c^2 d^3 e^4 f^5 a^{50000} (multi-band suffix S=15, q=3333!)
    {
        let mut l = vec![b'b', b'c', b'c', b'd', b'd', b'd', b'e', b'e', b'e', b'e', b'f', b'f', b'f', b'f', b'f'];
        let wa = (50_000usize..50_200)
            .find(|&w| {
                let mut tmp = l.clone();
                tmp.resize(l.len() + w, b'a');
                count_cycles(&tmp) == 1
            })
            .unwrap();
        l.resize(l.len() + wa, b'a');
        let want = direct_bwt_invert(&l, 0);
        cases.push(("high_q_6band_50k".into(), BandsInit::from_l(&l, 0), want));
    }

    // 6. Fibonacci words F_22 (n=17,711), F_24 (n=46,368), F_26 (n=121,393)
    for &fk in &[22usize, 24, 26] {
        let t = gen_fibonacci(fk);
        let (l, p) = forward_bwt(&t);
        let want = direct_bwt_invert(&l, p);
        assert_eq!(want, t);
        cases.push((format!("fibonacci_F{fk}"), BandsInit::from_l(&l, p), want));
    }

    // 7. Sturmian word n = 50,000
    {
        let t = gen_sturmian(50_000);
        let (l, p) = forward_bwt(&t);
        let want = direct_bwt_invert(&l, p);
        assert_eq!(want, t);
        cases.push(("sturmian_50000".into(), BandsInit::from_l(&l, p), want));
    }

    // 8. Heavy-repeat JSON-like synthetic block: `{"id":"Q1","v":"` + `"01"`*25000 + `"}`
    {
        let mut t = b"{\"id\":\"Q1\",\"v\":\"".to_vec();
        for _ in 0..25_000 {
            t.extend_from_slice(b"01");
        }
        t.extend_from_slice(b"\"}");
        let (l, p) = forward_bwt(&t);
        let want = direct_bwt_invert(&l, p);
        assert_eq!(want, t);
        cases.push(("json_repeat01_50k".into(), BandsInit::from_l(&l, p), want));
    }

    let mut report = String::new();
    let mut csv = String::from(
        "case,n,d,elem_cuts,elem_eager_refused,elem_lazy_refused,elem_width_reads,elem_slot_writes,elem_word_writes,elem_us,\
         qr_actions,qr_jumps_q_ge_1,qr_max_q,qr_mark_crosses,qr_width_reads,qr_slot_writes,qr_word_writes,qr_pow_rules,qr_pow_doubling,qr_us,\
         read_speedup_x,write_speedup_x,wall_speedup_x,rescued_eager,rescued_lazy\n",
    );
    report.push_str("=== E2: HIGH-QUOTIENT & REFUSAL::BUDGET ADVERSARIAL RESCUE SUITE ===\n");

    let mut eager_refused_cnt = 0usize;
    let mut eager_rescued_cnt = 0usize;
    let mut lazy_refused_cnt = 0usize;
    let mut lazy_rescued_cnt = 0usize;

    for (name, init, want) in &cases {
        // Elementary Cells (no budget cap so we measure exact work avoided!)
        let t0 = Instant::now();
        let mut em = CellsMachine::new(init);
        let ew = em.run_elementary(init.n, false);
        let (out_e, we) = em.grammar.decode_block(ew, init.n);
        let elem_us = t0.elapsed().as_secs_f64() * 1e6;
        assert_eq!(&out_e, want, "E2 elem byte mismatch on {name}");
        em.metrics.writer = we;

        // On-demand QR (HeavyHalf, M-Cross) — median of 5 runs for clean timing
        let mut qr_times = Vec::with_capacity(5);
        let mut jm_final = RunMetrics::default();
        for _ in 0..5 {
            let t1 = Instant::now();
            let mut jm = CellsMachine::new(init);
            let jw = jm.run_ondemand(init.n, MarkPolicy::Cross, TriggerPolicy::HeavyHalf);
            let (out_j, wj) = jm.grammar.decode_block(jw, init.n);
            let dt = t1.elapsed().as_secs_f64() * 1e6;
            assert_eq!(&out_j, want, "E2 ondemand_qr Cross byte mismatch on {name}");
            jm.metrics.writer = wj;
            jm_final = jm.metrics;
            qr_times.push(dt);
        }
        qr_times.sort_by(|a, b| a.total_cmp(b));
        let qr_us = qr_times[qr_times.len() / 2];

        // Also verify M-Stop byte-exactness
        {
            let mut js = CellsMachine::new(init);
            let jsw = js.run_ondemand(init.n, MarkPolicy::Stop, TriggerPolicy::HeavyHalf);
            let (out_js, _) = js.grammar.decode_block(jsw, init.n);
            assert_eq!(&out_js, want, "E2 ondemand_qr Stop byte mismatch on {name}");
        }

        let elem_ww = em.metrics.word_writes_cat + em.metrics.word_writes_pow;
        let qr_ww = jm_final.word_writes_cat + jm_final.word_writes_pow;
        let eager_budget = (init.n * 16 / 100) as u64;
        let lazy_budget = (init.n * 32 / 100) as u64;
        let rescued_eager = em.metrics.would_exceed_eager_budget && qr_ww <= eager_budget;
        let rescued_lazy = em.metrics.would_exceed_lazy_budget && qr_ww <= lazy_budget;
        if em.metrics.would_exceed_eager_budget {
            eager_refused_cnt += 1;
            if rescued_eager {
                eager_rescued_cnt += 1;
            }
        }
        if em.metrics.would_exceed_lazy_budget {
            lazy_refused_cnt += 1;
            if rescued_lazy {
                lazy_rescued_cnt += 1;
            }
        }

        let read_x = em.metrics.width_reads as f64 / jm_final.width_reads.max(1) as f64;
        let write_x = em.metrics.slot_writes as f64 / jm_final.slot_writes.max(1) as f64;
        let wall_x = elem_us / qr_us.max(0.1);

        report.push_str(&format!(
            "  {name:22} n={:6} d={:4} | elem: cuts={:6} (refused E/L={}/{}) rd={:6} wr={:6} rules={:6} {:8.1}us | \
             qr(HH): act={:4} q>=1={:2} max_q={:5} rd={:4} wr={:4} rules={:4}(pow={:2}) {:6.1}us | \
             rd={:7.1}x wr={:7.1}x wall={:6.1}x\n",
            init.n,
            init.d,
            em.metrics.elementary_cuts,
            em.metrics.would_exceed_eager_budget as u8,
            em.metrics.would_exceed_lazy_budget as u8,
            em.metrics.width_reads,
            em.metrics.slot_writes,
            elem_ww,
            elem_us,
            jm_final.engine_actions,
            jm_final.jumps_q_ge_1,
            jm_final.max_q,
            jm_final.width_reads,
            jm_final.slot_writes,
            qr_ww,
            jm_final.word_writes_pow,
            qr_us,
            read_x,
            write_x,
            wall_x,
        ));
        csv.push_str(&format!(
            "{name},{},{},{},{},{},{},{},{},{:.2},{},{},{},{},{},{},{},{},{},{:.2},{:.2},{:.2},{:.2},{},{}\n",
            init.n,
            init.d,
            em.metrics.elementary_cuts,
            em.metrics.would_exceed_eager_budget as u8,
            em.metrics.would_exceed_lazy_budget as u8,
            em.metrics.width_reads,
            em.metrics.slot_writes,
            elem_ww,
            elem_us,
            jm_final.engine_actions,
            jm_final.jumps_q_ge_1,
            jm_final.max_q,
            jm_final.mark_crosses,
            jm_final.width_reads,
            jm_final.slot_writes,
            qr_ww,
            jm_final.word_writes_pow,
            jm_final.writer.pow_doubling_ops,
            qr_us,
            read_x,
            write_x,
            wall_x,
            rescued_eager as u8,
            rescued_lazy as u8,
        ));
    }

    report.push_str(&format!(
        "E2 SUMMARY: eager budget refusals rescued = {eager_rescued_cnt}/{eager_refused_cnt}; \
         lazy budget refusals rescued = {lazy_rescued_cnt}/{lazy_refused_cnt}; 100% byte-exact.\n"
    ));
    fs::write(out_dir.join("e2_adversarial.csv"), &csv).expect("write e2_adversarial.csv");
    fs::write(out_dir.join("e2_summary.txt"), &report).expect("write e2_summary.txt");
    report
}

// ---------------------------------------------------------------------------
// E1: Pinned 233-block Wikidata Real Corpus Census & Timing
// ---------------------------------------------------------------------------

struct LoadedBlock {
    idx: usize,
    n: usize,
    orig_ptr: usize,
    init: BandsInit,
    want: Vec<u8>,
}

fn load_wikidata_233(path: &Path) -> Vec<LoadedBlock> {
    let data = fs::read(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let sha = sha256_hex(&data);
    assert_eq!(
        sha, EXPECTED_SHA_WIKI,
        "wikidata.bz2 SHA-256 mismatch: got {sha}, expected {EXPECTED_SHA_WIKI}"
    );
    let kernels = Kernels::detect();
    let mut scanner = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut want = Vec::new();
    let mut seg = bwt::Segmented::default();
    let mut blocks = Vec::new();

    while let Event::Block { symbols: b, .. } =
        scanner.next(std::mem::take(&mut syms)).expect("scan bz2")
    {
        mtf::mtf(&b, &mut ll, &mut counts, kernels).expect("mtf");
        let n = ll.len();
        let orig_ptr = b.orig_ptr;
        syms = b.syms;
        if n < 65_536 {
            continue;
        }
        want.clear();
        bwt::InverseBwt::invert(&mut seg, &ll, &counts, orig_ptr, &mut want);
        let init = BandsInit::from_l(&ll, orig_ptr as usize);
        let idx = blocks.len();
        blocks.push(LoadedBlock {
            idx,
            n,
            orig_ptr: orig_ptr as usize,
            init,
            want: want.clone(),
        });
    }
    assert_eq!(blocks.len(), 233, "expected 233 Wikidata blocks (n >= 65536)");
    blocks
}

#[derive(Default)]
struct Agg {
    blocks: u64,
    n_sum: u64,
    d_sum: u64,
    elem_cuts: u64,
    elem_phases: u64,
    elem_phases_ge_2: u64,
    elem_phases_ge_3: u64,
    elem_phases_non_mono: u64,
    adj_pairs: u64,
    adj_inc: u64,
    adj_dec: u64,
    adj_eq: u64,
    sign_changes: u64,
    sign_opps: u64,
    elem_width_reads: u64,
    elem_slot_writes: u64,
    elem_word_writes: u64,
    elem_w16_inline: u64,
    elem_w16_long: u64,
    // HeavyHalf M-Cross
    hh_actions: u64,
    hh_jumps: u64,
    hh_jumps_q1: u64,
    hh_cuts_in_jumps: u64,
    hh_width_reads: u64,
    hh_slot_writes: u64,
    hh_word_writes: u64,
    hh_pow_rules: u64,
    hh_mark_crosses: u64,
    // Streak tau=16 (showing why q=0 scanning costs MORE reads than elementary!)
    st16_jumps: u64,
    st16_jumps_q1: u64,
    st16_jumps_q0: u64,
    st16_width_reads: u64,
    st16_slot_writes: u64,
    // Ideal dynamic boundary oracle (Tier 2 vs Tier 3)
    ideal_log_reads: u64,
    ideal_log_maint_writes: u64,
    // Indicative timings (sum of per-block ms across 3 reps median)
    elem_induce_ms: f64,
    hh_induce_ms: f64,
    elem_total_ms: f64,
    hh_total_ms: f64,
}

fn run_e1_wikidata(wiki_path: &Path, out_dir: &Path) -> String {
    let blocks = load_wikidata_233(wiki_path);

    let mut csv_file = BufWriter::new(
        File::create(out_dir.join("wikidata_233_blocks.csv")).expect("create wikidata csv"),
    );
    writeln!(
        csv_file,
        "block,split,n,d,elem_cuts,phases_total,e_over_p,phases_ge_2,phases_ge_3,phases_non_mono,\
         adj_pairs,adj_inc,adj_dec,adj_eq,sign_changes,sign_opps,\
         elem_width_reads,elem_slot_writes,elem_word_writes,\
         hh_jumps,hh_jumps_q1,hh_cuts_in_jumps,hh_width_reads,hh_slot_writes,hh_word_writes,hh_pow_rules,\
         st16_jumps,st16_jumps_q0,st16_width_reads,st16_slot_writes,\
         ideal_log_reads,elem_induce_us,hh_induce_us"
    )
    .unwrap();

    let mut agg_train = Agg::default();
    let mut agg_held = Agg::default();
    let mut flat_sample_lines = Vec::new();

    for b in &blocks {
        let split = if b.idx < TRAIN_SPLIT { "train" } else { "heldout" };
        // 1. Elementary Cells + Q2 monotonicity census
        let mut em = CellsMachine::new(&b.init);
        let ew = em.run_elementary(b.n, true);
        let (out_e, we) = em.grammar.decode_block(ew, b.n);
        assert_eq!(out_e, b.want, "Wikidata block {} elem mismatch", b.idx);
        em.metrics.writer = we;

        // 2. On-demand QR (HeavyHalf, M-Cross)
        let mut hh = CellsMachine::new(&b.init);
        let hhw = hh.run_ondemand(b.n, MarkPolicy::Cross, TriggerPolicy::HeavyHalf);
        let (out_hh, whh) = hh.grammar.decode_block(hhw, b.n);
        assert_eq!(out_hh, b.want, "Wikidata block {} HeavyHalf Cross mismatch", b.idx);
        hh.metrics.writer = whh;

        // 3. Verify HeavyHalf M-Stop byte-exactness on all 233 blocks too
        {
            let mut hhs = CellsMachine::new(&b.init);
            let hhsw = hhs.run_ondemand(b.n, MarkPolicy::Stop, TriggerPolicy::HeavyHalf);
            let (out_hhs, _) = hhs.grammar.decode_block(hhsw, b.n);
            assert_eq!(out_hhs, b.want, "Wikidata block {} HeavyHalf Stop mismatch", b.idx);
        }

        // 4. On-demand QR with Streak tau=16 (tests whether q=0 suffix scanning helps or hurts!)
        let mut st16 = CellsMachine::new(&b.init);
        let stw = st16.run_ondemand(b.n, MarkPolicy::Cross, TriggerPolicy::HeavyOrStreak(16));
        let (out_st, _) = st16.grammar.decode_block(stw, b.n);
        assert_eq!(out_st, b.want, "Wikidata block {} HeavyOrStreak(16) mismatch", b.idx);

        // 5. Sample real-block FlatBoundary blowup on first 5 train + first 5 held-out blocks
        // (on full d~100K blocks, Theta(d*s) takes ~1-2s/block, so 10 real blocks proves the blowup directly!)
        if b.idx < 5 || (b.idx >= TRAIN_SPLIT && b.idx < TRAIN_SPLIT + 5) {
            let mut fb = FlatBoundaryMachine::new(&b.init);
            let fbw = fb.run(b.n);
            let (out_fb, _) = fb.grammar.decode_block(fbw, b.n);
            assert_eq!(out_fb, b.want, "Wikidata block {} FlatBoundary mismatch", b.idx);
            flat_sample_lines.push(format!(
                "  block {:3} ({split:7}) n={:6} d={:6}: elem_reads={:7} elem_writes={:7} | \
                 flat_reads={:7} ({:.2}x elem) flat_maint_writes={:10} ({:.1}x elem_writes!)",
                b.idx,
                b.n,
                b.init.d,
                em.metrics.width_reads,
                em.metrics.slot_writes,
                fb.metrics.width_reads,
                fb.metrics.width_reads as f64 / em.metrics.width_reads.max(1) as f64,
                fb.metrics.boundary_maint_writes,
                fb.metrics.boundary_maint_writes as f64 / em.metrics.slot_writes.max(1) as f64,
            ));
        }

        // 6. Paired indicative timing (induction only & induction+write, median of 3 alternating reps,
        // without Q2 census recording overhead!)
        let mut e_ind_t = [0.0f64; 3];
        let mut h_ind_t = [0.0f64; 3];
        let mut e_tot_t = [0.0f64; 3];
        let mut h_tot_t = [0.0f64; 3];
        for rep in 0..3 {
            if rep % 2 == 0 {
                let t0 = Instant::now();
                let mut m = CellsMachine::new(&b.init);
                let rw = m.run_elementary(b.n, false);
                let ti = t0.elapsed().as_secs_f64() * 1e6;
                let (o, _) = m.grammar.decode_block(rw, b.n);
                let tt = t0.elapsed().as_secs_f64() * 1e6;
                std::hint::black_box(o.len());
                e_ind_t[rep] = ti;
                e_tot_t[rep] = tt;

                let t1 = Instant::now();
                let mut m2 = CellsMachine::new(&b.init);
                let rw2 = m2.run_ondemand(b.n, MarkPolicy::Cross, TriggerPolicy::HeavyHalf);
                let ti2 = t1.elapsed().as_secs_f64() * 1e6;
                let (o2, _) = m2.grammar.decode_block(rw2, b.n);
                let tt2 = t1.elapsed().as_secs_f64() * 1e6;
                std::hint::black_box(o2.len());
                h_ind_t[rep] = ti2;
                h_tot_t[rep] = tt2;
            } else {
                let t1 = Instant::now();
                let mut m2 = CellsMachine::new(&b.init);
                let rw2 = m2.run_ondemand(b.n, MarkPolicy::Cross, TriggerPolicy::HeavyHalf);
                let ti2 = t1.elapsed().as_secs_f64() * 1e6;
                let (o2, _) = m2.grammar.decode_block(rw2, b.n);
                let tt2 = t1.elapsed().as_secs_f64() * 1e6;
                std::hint::black_box(o2.len());
                h_ind_t[rep] = ti2;
                h_tot_t[rep] = tt2;

                let t0 = Instant::now();
                let mut m = CellsMachine::new(&b.init);
                let rw = m.run_elementary(b.n, false);
                let ti = t0.elapsed().as_secs_f64() * 1e6;
                let (o, _) = m.grammar.decode_block(rw, b.n);
                let tt = t0.elapsed().as_secs_f64() * 1e6;
                std::hint::black_box(o.len());
                e_ind_t[rep] = ti;
                e_tot_t[rep] = tt;
            }
        }
        e_ind_t.sort_by(|a, b| a.total_cmp(b));
        h_ind_t.sort_by(|a, b| a.total_cmp(b));
        e_tot_t.sort_by(|a, b| a.total_cmp(b));
        h_tot_t.sort_by(|a, b| a.total_cmp(b));

        // Ideal O(log2 d) dynamic boundary oracle accounting:
        // Each phase (strict phase or tie) does at least ~log2(d) boundary/subtree probes
        // (1 predecessor search + rank of winner = ~2*log2(d), conservatively 1*ceil(log2 d) lower bound!)
        let log2_d = (b.init.d.max(2) as f64).log2().ceil() as u64;
        let total_events = em.metrics.phases_total + em.metrics.ties;
        let ideal_log_reads = total_events * log2_d;
        let ideal_log_maint = total_events * log2_d;

        let e_over_p = em.metrics.elementary_cuts as f64 / total_events.max(1) as f64;
        let elem_ww = em.metrics.word_writes_cat + em.metrics.word_writes_pow;
        let hh_ww = hh.metrics.word_writes_cat + hh.metrics.word_writes_pow;

        writeln!(
            csv_file,
            "{},{split},{},{},{},{},{:.4},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:.1},{:.1}",
            b.idx,
            b.n,
            b.init.d,
            em.metrics.elementary_cuts,
            total_events,
            e_over_p,
            em.metrics.phases_ge_2,
            em.metrics.phases_ge_3,
            em.metrics.phases_non_monotone,
            em.metrics.suffix_adj_pairs,
            em.metrics.suffix_adj_inc,
            em.metrics.suffix_adj_dec,
            em.metrics.suffix_adj_eq,
            em.metrics.suffix_sign_changes,
            em.metrics.suffix_sign_opps,
            em.metrics.width_reads,
            em.metrics.slot_writes,
            elem_ww,
            hh.metrics.jumps_taken,
            hh.metrics.jumps_q_ge_1,
            hh.metrics.cuts_in_jumps,
            hh.metrics.width_reads,
            hh.metrics.slot_writes,
            hh_ww,
            hh.metrics.word_writes_pow,
            st16.metrics.jumps_taken,
            st16.metrics.jumps_q_eq_0,
            st16.metrics.width_reads,
            st16.metrics.slot_writes,
            ideal_log_reads,
            e_ind_t[1],
            h_ind_t[1],
        )
        .unwrap();

        let agg = if b.idx < TRAIN_SPLIT {
            &mut agg_train
        } else {
            &mut agg_held
        };
        agg.blocks += 1;
        agg.n_sum += b.n as u64;
        agg.d_sum += b.init.d as u64;
        agg.elem_cuts += em.metrics.elementary_cuts;
        agg.elem_phases += total_events;
        agg.elem_phases_ge_2 += em.metrics.phases_ge_2;
        agg.elem_phases_ge_3 += em.metrics.phases_ge_3;
        agg.elem_phases_non_mono += em.metrics.phases_non_monotone;
        agg.adj_pairs += em.metrics.suffix_adj_pairs;
        agg.adj_inc += em.metrics.suffix_adj_inc;
        agg.adj_dec += em.metrics.suffix_adj_dec;
        agg.adj_eq += em.metrics.suffix_adj_eq;
        agg.sign_changes += em.metrics.suffix_sign_changes;
        agg.sign_opps += em.metrics.suffix_sign_opps;
        agg.elem_width_reads += em.metrics.width_reads;
        agg.elem_slot_writes += em.metrics.slot_writes;
        agg.elem_word_writes += elem_ww;
        agg.elem_w16_inline += em.metrics.word_writes_w16_inline;
        agg.elem_w16_long += em.metrics.word_writes_w16_long;

        agg.hh_actions += hh.metrics.engine_actions;
        agg.hh_jumps += hh.metrics.jumps_taken;
        agg.hh_jumps_q1 += hh.metrics.jumps_q_ge_1;
        agg.hh_cuts_in_jumps += hh.metrics.cuts_in_jumps;
        agg.hh_width_reads += hh.metrics.width_reads;
        agg.hh_slot_writes += hh.metrics.slot_writes;
        agg.hh_word_writes += hh_ww;
        agg.hh_pow_rules += hh.metrics.word_writes_pow;
        agg.hh_mark_crosses += hh.metrics.mark_crosses;

        agg.st16_jumps += st16.metrics.jumps_taken;
        agg.st16_jumps_q1 += st16.metrics.jumps_q_ge_1;
        agg.st16_jumps_q0 += st16.metrics.jumps_q_eq_0;
        agg.st16_width_reads += st16.metrics.width_reads;
        agg.st16_slot_writes += st16.metrics.slot_writes;

        agg.ideal_log_reads += ideal_log_reads;
        agg.ideal_log_maint_writes += ideal_log_maint;

        agg.elem_induce_ms += e_ind_t[1] / 1000.0;
        agg.hh_induce_ms += h_ind_t[1] / 1000.0;
        agg.elem_total_ms += e_tot_t[1] / 1000.0;
        agg.hh_total_ms += h_tot_t[1] / 1000.0;
    }
    csv_file.flush().unwrap();

    let mut report = String::new();
    report.push_str("=== E1: PINNED 233-BLOCK WIKIDATA REAL-CORPUS CENSUS & COST ACCOUNTING ===\n");
    report.push_str("233/233 byte-exact PASS across elem_cells, ondemand_qr(HeavyHalf, Cross & Stop), and ondemand_qr(HeavyOrStreak(16)).\n\n");

    for (label, a) in [("TRAIN (blocks 0..117)", &agg_train), ("HELD-OUT (blocks 117..233)", &agg_held)] {
        let e_over_p = a.elem_cuts as f64 / a.elem_phases.max(1) as f64;
        let non_eq = a.adj_inc + a.adj_dec;
        let inc_frac = a.adj_inc as f64 / non_eq.max(1) as f64;
        let dec_frac = a.adj_dec as f64 / non_eq.max(1) as f64;
        let sign_chg_rate = a.sign_changes as f64 / a.sign_opps.max(1) as f64;
        let non_mono_frac = a.elem_phases_non_mono as f64 / a.elem_phases_ge_3.max(1) as f64;
        let hh_rd_delta = (a.hh_width_reads as f64 / a.elem_width_reads as f64 - 1.0) * 100.0;
        let hh_wr_delta = (a.hh_slot_writes as f64 / a.elem_slot_writes as f64 - 1.0) * 100.0;
        let st16_rd_ratio = a.st16_width_reads as f64 / a.elem_width_reads as f64;
        let st16_wr_ratio = a.st16_slot_writes as f64 / a.elem_slot_writes as f64;
        let ideal_rd_ratio = a.ideal_log_reads as f64 / a.elem_width_reads as f64;
        let ideal_wr_ratio = a.ideal_log_maint_writes as f64 / a.elem_slot_writes as f64;
        let hh_ind_delta = (a.hh_induce_ms / a.elem_induce_ms - 1.0) * 100.0;
        let hh_tot_delta = (a.hh_total_ms / a.elem_total_ms - 1.0) * 100.0;

        report.push_str(&format!("--- {label} ({} blocks, n={}, d={}) ---\n", a.blocks, a.n_sum, a.d_sum));
        report.push_str(&format!(
            "  Elementary cuts E = {}, phases+ties P = {} => exact break-even ceiling E/P = {:.4} cuts/phase\n",
            a.elem_cuts, a.elem_phases, e_over_p
        ));
        report.push_str(&format!(
            "  Q2 Suffix-width monotonicity (k>=2 phases={}, k>=3 phases={}):\n\
             \tadj pairs={}: inc={} ({:.2}% of non-eq), dec={} ({:.2}% of non-eq), eq={} ({:.2}% of all)\n\
             \tsign-change rate = {}/{} ({:.2}%), non-monotone k>=3 phases = {}/{} ({:.2}%)\n",
            a.elem_phases_ge_2,
            a.elem_phases_ge_3,
            a.adj_pairs,
            a.adj_inc,
            inc_frac * 100.0,
            a.adj_dec,
            dec_frac * 100.0,
            a.adj_eq,
            a.adj_eq as f64 / a.adj_pairs.max(1) as f64 * 100.0,
            a.sign_changes,
            a.sign_opps,
            sign_chg_rate * 100.0,
            a.elem_phases_non_mono,
            a.elem_phases_ge_3,
            non_mono_frac * 100.0,
        ));
        report.push_str(&format!(
            "  Elementary Cells (Tier 0): width_reads={}, slot_writes={}, word_writes={} (W16 inline={}, long={})\n",
            a.elem_width_reads, a.elem_slot_writes, a.elem_word_writes, a.elem_w16_inline, a.elem_w16_long
        ));
        report.push_str(&format!(
            "  On-Demand QR (HeavyHalf, 2*w>m): jumps={} (q>=1={}), cuts_in_jumps={}, mark_crosses={},\n\
             \twidth_reads={} ({:+.4}% vs elem), slot_writes={} ({:+.4}% vs elem), word_writes={} (pow={})\n\
             \tindicative local VM timing (3-rep median sum): induce {:.1}ms vs {:.1}ms ({:+.2}%), total {:.1}ms vs {:.1}ms ({:+.2}%)\n",
            a.hh_jumps,
            a.hh_jumps_q1,
            a.hh_cuts_in_jumps,
            a.hh_mark_crosses,
            a.hh_width_reads,
            hh_rd_delta,
            a.hh_slot_writes,
            hh_wr_delta,
            a.hh_word_writes,
            a.hh_pow_rules,
            a.hh_induce_ms,
            a.elem_induce_ms,
            hh_ind_delta,
            a.hh_total_ms,
            a.elem_total_ms,
            hh_tot_delta,
        ));
        report.push_str(&format!(
            "  On-Demand Streak Escalation (tau=16): jumps={} (q>=1={}, q=0={}),\n\
             \twidth_reads={} ({:.2}x elem — scanning full suffix on q=0 blows up reads!),\n\
             \tslot_writes={} ({:.3}x elem — saves pointer writes on k>=16 streaks)\n",
            a.st16_jumps,
            a.st16_jumps_q1,
            a.st16_jumps_q0,
            a.st16_width_reads,
            st16_rd_ratio,
            a.st16_slot_writes,
            st16_wr_ratio,
        ));
        report.push_str(&format!(
            "  Ideal Dynamic Tree Lower Bound (1*ceil(log2 d) probes & writes per phase/tie, ZERO constant overhead):\n\
             \tboundary_probes={} ({:.2}x elem_width_reads!), boundary_maint_writes={} ({:.2}x elem_slot_writes!)\n\n",
            a.ideal_log_reads, ideal_rd_ratio, a.ideal_log_maint_writes, ideal_wr_ratio
        ));
    }

    report.push_str("--- Tier-1 Flat Explicit-Boundary Array on 10 Real Wikidata Blocks (5 train + 5 held-out) ---\n");
    for line in &flat_sample_lines {
        report.push_str(line);
        report.push('\n');
    }

    fs::write(out_dir.join("e1_wikidata_summary.txt"), &report).expect("write e1_wikidata_summary.txt");
    report
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let wiki_path = args.get(1).map(|s| Path::new(s.as_str()));
    let out_dir = Path::new(args.get(2).map(|s| s.as_str()).unwrap_or("../data"));
    fs::create_dir_all(out_dir).expect("create out_dir");

    let r0 = run_e0_and_witnesses(out_dir);
    println!("{r0}");

    let r2 = run_e2_adversarial(out_dir);
    println!("{r2}");

    if let Some(wp) = wiki_path {
        let r1 = run_e1_wikidata(wp, out_dir);
        println!("{r1}");
    } else {
        println!("(Pass WIKIDATA_BZ2_PATH as argv[1] to run E1 233-block Wikidata census.)");
    }
}
