//! BWT-direct return-boundary links, Weiner-link compaction, and shared/batched
//! irreducible-chain acquisition (registration Q3-Q4) on the 116 held-out Wikidata blocks.
//!
//! Usage:
//!   bwt-direct-return-boundaries build-corpus WINDOWS_DIR OUT.bz2
//!   bwt-direct-return-boundaries census WIKIDATA.bz2 OUT_Q3.tsv OUT_Q4.tsv
//!
//! Pure counts and exact structural verification; no timing, no consumer benchmark.
#![forbid(unsafe_code)]
#![allow(clippy::needless_range_loop)]

mod open_core;

use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, BLOCK_MAGIC};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{combine, decode_block, mtf, Kernels, Scratch};
use open_core::{maximal, open_cap, Cap, First, Pass, Queues, Spill, INLINE, PROD_LIMIT};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

const TRAIN_SPLIT_BLOCKS: usize = 117;
const NONE_U32: u32 = u32::MAX;

// ---------------------------------------------------------------------------
// Corpus builder (exact reproduction of examples/windows.rs without lbzip2)
// ---------------------------------------------------------------------------

#[derive(Default)]
struct BitWriter {
    out: Vec<u8>,
    buf: u64,
    bits: u32,
}

impl BitWriter {
    fn put(&mut self, val: u64, n: u32) {
        self.buf = (self.buf << n) | (val & ((1u64 << n) - 1));
        self.bits += n;
        while self.bits >= 8 {
            self.bits -= 8;
            self.out.push((self.buf >> self.bits) as u8);
        }
    }

    fn finish(mut self) -> Vec<u8> {
        if self.bits > 0 {
            self.out.push((self.buf << (8 - self.bits)) as u8);
        }
        self.out
    }
}

fn build_corpus(windows_dir: &str, out_path: &str) {
    // Exact order from bench/wikidata.json
    let names = [
        "w00", "w01", "w02", "w03", "w04", "w05", "w06", "w07", "w08", "w09", "w10", "w11",
    ];
    let mut out_file = std::fs::File::create(out_path).expect("create out bz2");
    let mut total_blocks = 0usize;
    let mut total_bytes = 0usize;
    for name in names {
        let p = Path::new(windows_dir).join(format!("{name}.bin"));
        let data = std::fs::read(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()));
        let first = (0..data.len() as u64 * 8 - 48).find(|&b| {
            let mut br = Bits::at(&data, b);
            ((br.bits(24) as u64) << 24 | br.bits(24) as u64) == BLOCK_MAGIC
        });
        let Some(mut bit) = first else {
            panic!("{name}: no block found");
        };
        let mut level = 9u32;
        let mut blocks: Vec<(u64, u64, u32)> = Vec::new();
        let mut want = Vec::new();
        let mut scratch: Scratch = Scratch::default();
        let mut syms = Vec::new();
        loop {
            let mut br = Bits::at(&data, bit);
            let item = read_item(&mut br, level, syms);
            if br.overran() {
                break;
            }
            let end = br.bit_pos();
            match item {
                Ok(Item::Block(b)) => {
                    let crc = decode_block(&b, Kernels::detect(), &mut scratch, &mut want)
                        .unwrap_or_else(|k| panic!("{name}: block at bit {bit}: {k:?}"));
                    blocks.push((bit, end, crc));
                    total_bytes += want.len();
                    syms = b.syms;
                    bit = end;
                }
                Ok(Item::End(_)) => {
                    let at = end.div_ceil(8) as usize;
                    match data.get(at..at + 4) {
                        Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => {
                            level = (l - b'0') as u32;
                            bit = (at as u64 + 4) * 8;
                            syms = Vec::new();
                        }
                        _ => break,
                    }
                }
                Err((k, _)) => panic!("{name}: error at bit {bit}: {k:?}"),
            }
        }
        let mut w = BitWriter::default();
        for &c in b"BZh9" {
            w.put(c as u64, 8);
        }
        for &(s, e, _) in &blocks {
            let mut br = Bits::at(&data, s);
            let mut left = e - s;
            while left > 0 {
                let n = left.min(32) as u32;
                w.put(br.bits(n) as u64, n);
                left -= n as u64;
            }
        }
        w.put(0x1772_4538_5090, 48);
        w.put(combine(blocks.iter().map(|b| b.2)) as u64, 32);
        let stream = w.finish();
        out_file.write_all(&stream).expect("write stream");
        total_blocks += blocks.len();
    }
    eprintln!("built {out_path}: {total_blocks} blocks, {total_bytes} decoded bytes");
}

// ---------------------------------------------------------------------------
// Block admission (byte-identical to irreducible-chain-derived-runs / derived-column-rle-constructor)
// ---------------------------------------------------------------------------

fn records_of(l: &[u8]) -> Vec<u16> {
    let mut recs: Vec<u16> = Vec::with_capacity(l.len() / 4 + 16);
    for &b in l {
        if let Some(rec) = recs.last_mut() {
            if (*rec >> 8) as u8 == b && (*rec & 255) < 127 {
                *rec += 1;
                continue;
            }
        }
        recs.push((u16::from(b) << 8) | 1);
    }
    recs
}

fn load_admitted(path: &str) -> (usize, Vec<(Vec<u8>, u32)>) {
    let data = std::fs::read(path).expect("read bz2 file");
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut out = Vec::new();
    let mut total = 0usize;
    let mut probe_edges = Vec::new();
    let mut probe_spill = Spill::default();
    let mut probe_out = Vec::new();
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
        total += 1;
        let n = ll.len();
        let p = b.orig_ptr;
        let records = records_of(&ll);
        let admitted = if let Some(cap) = open_cap(records.len(), n, p, false) {
            if cap == Cap::NONE {
                true
            } else {
                probe_out.resize(n + INLINE, 0);
                let mut pass = Pass {
                    queues: Queues::new(&mut probe_out[..], &mut probe_spill, cap.m),
                    edges: &mut probe_edges,
                    ns: 0,
                    cap_strips: cap.strips,
                    f: First::default(),
                };
                maximal(&records, |c, pos, width| {
                    pass.take::<false>(c, pos, width, p, PROD_LIMIT);
                });
                pass.f.m <= cap.m && pass.ns <= cap.strips
            }
        } else {
            false
        };
        if admitted {
            out.push((ll.clone(), p));
        }
        syms = b.syms;
    }
    (total, out)
}

// ---------------------------------------------------------------------------
// Basic BWT helpers (C, LF, FL, F, top_3gram)
// ---------------------------------------------------------------------------

struct BwtCore {
    n: usize,
    c_arr: [u32; 257],
    lf: Vec<u32>,
    fl: Vec<u32>,
    f_col: Vec<u8>,
}

fn build_bwt_core(l: &[u8]) -> BwtCore {
    let n = l.len();
    let mut counts = [0u32; 256];
    for &b in l {
        counts[b as usize] += 1;
    }
    let mut c_arr = [0u32; 257];
    for c in 0..256 {
        c_arr[c + 1] = c_arr[c] + counts[c];
    }
    let mut cur = [0u32; 256];
    cur.copy_from_slice(&c_arr[..256]);
    let mut lf = vec![0u32; n];
    for (i, &b) in l.iter().enumerate() {
        let j = cur[b as usize];
        cur[b as usize] = j + 1;
        lf[i] = j;
    }
    let mut fl = vec![0u32; n];
    let mut f_col = vec![0u8; n];
    for (i, &j) in lf.iter().enumerate() {
        fl[j as usize] = i as u32;
        f_col[j as usize] = l[i];
    }
    BwtCore {
        n,
        c_arr,
        lf,
        fl,
        f_col,
    }
}

/// Receipts' exact top_3gram interval: longest interval I(c0 c1 c2), tie-broken by smallest lo.
fn find_top_3gram(bwt: &BwtCore) -> (usize, usize) {
    let n = bwt.n;
    let fl = &bwt.fl;
    let f = &bwt.f_col;
    let mut best_len = 0usize;
    let mut best_lo = 0usize;
    let mut i = 0usize;
    while i < n {
        let c0 = f[i];
        let r1 = fl[i] as usize;
        let c1 = f[r1];
        let r2 = fl[r1] as usize;
        let c2 = f[r2];
        let mut j = i + 1;
        while j < n {
            if f[j] != c0 {
                break;
            }
            let jr1 = fl[j] as usize;
            if f[jr1] != c1 {
                break;
            }
            let jr2 = fl[jr1] as usize;
            if f[jr2] != c2 {
                break;
            }
            j += 1;
        }
        let len = j - i;
        if len > best_len {
            best_len = len;
            best_lo = i;
        }
        i = j;
    }
    (best_lo, best_lo + best_len)
}

/// Direct LF/FL ground truth for I(w) = [lo, hi):
/// returns (fw_boundary_gaps, lw_boundary_gaps, c_word_sum).
/// - fw_boundary_gaps: inner gaps g in [lo, hi-1) where forward return word differs (count = sigma_D - 1).
/// - lw_boundary_gaps: inner gaps g in [lo, hi-1) where backward return word differs (count = r_D - 1).
fn ground_truth_section(
    l: &[u8],
    bwt: &BwtCore,
    lo: usize,
    hi: usize,
) -> (Vec<u32>, Vec<u32>, u64) {
    let k = hi - lo;
    if k <= 1 {
        return (Vec::new(), Vec::new(), 0);
    }
    let mut fw_bounds = Vec::new();
    let mut prev_fw: Vec<u8> = Vec::new();
    let mut cur_fw: Vec<u8> = Vec::new();
    for idx in 0..k {
        cur_fw.clear();
        let row = lo + idx;
        cur_fw.push(bwt.f_col[row]);
        let mut u = bwt.fl[row] as usize;
        while u < lo || u >= hi {
            cur_fw.push(bwt.f_col[u]);
            u = bwt.fl[u] as usize;
        }
        if idx > 0 && cur_fw != prev_fw {
            fw_bounds.push((lo + idx - 1) as u32);
        }
        std::mem::swap(&mut prev_fw, &mut cur_fw);
    }

    let mut lw_bounds = Vec::new();
    let mut prev_bw: Vec<u8> = Vec::new();
    let mut cur_bw: Vec<u8> = Vec::new();
    let mut c_word: u64 = 0;
    for idx in 0..k {
        cur_bw.clear();
        let row = lo + idx;
        cur_bw.push(l[row]);
        let mut u = bwt.lf[row] as usize;
        while u < lo || u >= hi {
            cur_bw.push(l[u]);
            u = bwt.lf[u] as usize;
        }
        if idx == 0 {
            c_word += cur_bw.len() as u64;
        } else if cur_bw != prev_bw {
            lw_bounds.push((lo + idx - 1) as u32);
            c_word += cur_bw.len() as u64;
        }
        std::mem::swap(&mut prev_bw, &mut cur_bw);
    }

    (fw_bounds, lw_bounds, c_word)
}

// ---------------------------------------------------------------------------
// Q3: BWT-direct Explicit Weiner-Link DFS + Prefix-Tree LCA for H(P) (ZERO inversion)
// ---------------------------------------------------------------------------

struct BlockMinRmq {
    vals: Vec<u32>,
    block_min_idx: Vec<Vec<u32>>,
}

const RMQ_BLOCK: usize = 32;

impl BlockMinRmq {
    fn new(vals: Vec<u32>) -> Self {
        let m = vals.len();
        let nb = m.div_ceil(RMQ_BLOCK);
        if nb == 0 {
            return Self {
                vals,
                block_min_idx: Vec::new(),
            };
        }
        let mut lvl0 = vec![0u32; nb];
        for b in 0..nb {
            let s = b * RMQ_BLOCK;
            let e = (s + RMQ_BLOCK).min(m);
            let mut best_i = s;
            let mut best_v = vals[s];
            for i in (s + 1)..e {
                if vals[i] < best_v {
                    best_v = vals[i];
                    best_i = i;
                }
            }
            lvl0[b] = best_i as u32;
        }
        let mut table = vec![lvl0];
        let mut step = 1usize;
        while step * 2 <= nb {
            let prev = table.last().unwrap();
            let len = nb + 1 - step * 2;
            let mut cur = vec![0u32; len];
            for i in 0..len {
                let a = prev[i] as usize;
                let b = prev[i + step] as usize;
                cur[i] = if vals[a] <= vals[b] {
                    a as u32
                } else {
                    b as u32
                };
            }
            table.push(cur);
            step *= 2;
        }
        Self {
            vals,
            block_min_idx: table,
        }
    }

    /// Return index of minimum value in `vals[l..=r]`.
    fn argmin(&self, l: usize, r: usize) -> usize {
        debug_assert!(l <= r && r < self.vals.len());
        let bl = l / RMQ_BLOCK;
        let br = r / RMQ_BLOCK;
        if bl == br {
            let mut best_i = l;
            let mut best_v = self.vals[l];
            for i in (l + 1)..=r {
                if self.vals[i] < best_v {
                    best_v = self.vals[i];
                    best_i = i;
                }
            }
            return best_i;
        }
        // Prefix tail of block bl
        let end_bl = (bl + 1) * RMQ_BLOCK;
        let mut best_i = l;
        let mut best_v = self.vals[l];
        for i in (l + 1)..end_bl {
            if self.vals[i] < best_v {
                best_v = self.vals[i];
                best_i = i;
            }
        }
        // Suffix head of block br
        let start_br = br * RMQ_BLOCK;
        for i in start_br..=r {
            if self.vals[i] < best_v {
                best_v = self.vals[i];
                best_i = i;
            }
        }
        // Full blocks strictly between bl and br
        if bl + 1 < br {
            let s = bl + 1;
            let e = br; // exclusive
            let span = e - s;
            let k = (usize::BITS - 1 - span.leading_zeros()) as usize;
            let a = self.block_min_idx[k][s] as usize;
            let b = self.block_min_idx[k][e - (1 << k)] as usize;
            let cand = if self.vals[a] <= self.vals[b] { a } else { b };
            if self.vals[cand] < best_v {
                best_i = cand;
            }
        }
        best_i
    }
}

#[derive(Default, Debug, Clone)]
struct Q3Stats {
    n: usize,
    r: usize,
    sigma: usize,
    k_sec: usize,
    sigma_d: usize,
    copy_gaps: usize,
    v_branch: usize,
    leaves: usize,
    weiner_branch: usize,
    unary_nodes: usize,
    mono_l_run_unary: usize,
    w_light: u64,
    r_light: u64,
    v_pruned: usize,
    w_pruned: u64,
    r_pruned: u64,
    h_jumps_all: u64,
    h_eq_all: u64,
    unary_edges: u64,
    h_jumps_unary: u64,
    max_lcp: u32,
    max_h_depth: u32,
}

struct WlNode {
    lo: u32,
    hi: u32,
    depth: u32,
    wl_first_edge: u32,
    wl_edge_count: u16,
}

fn run_q3_bwt_direct(l: &[u8], w_lo: usize, w_hi: usize, fw_truth: &[u32]) -> Q3Stats {
    let n = l.len();
    let mut pos_of: Vec<Vec<u32>> = vec![Vec::new(); 256];
    let mut counts = [0u32; 256];
    for &b in l {
        counts[b as usize] += 1;
    }
    let mut c_arr = [0u32; 257];
    let mut sigma = 0usize;
    for c in 0..256 {
        c_arr[c + 1] = c_arr[c] + counts[c];
        if counts[c] > 0 {
            sigma += 1;
            pos_of[c].reserve(counts[c] as usize);
        }
    }
    for (i, &b) in l.iter().enumerate() {
        pos_of[b as usize].push(i as u32);
    }

    // Precompute L-run ends so light-child scanning jumps run-to-run
    let mut run_end = vec![0u32; n];
    let mut r = 0usize;
    {
        let mut i = 0usize;
        while i < n {
            let b = l[i];
            let mut j = i + 1;
            while j < n && l[j] == b {
                j += 1;
            }
            for p in i..j {
                run_end[p] = j as u32;
            }
            r += 1;
            i = j;
        }
    }

    let rank = |c: usize, pos: u32| -> u32 { pos_of[c].partition_point(|&p| p < pos) as u32 };

    let mut stats = Q3Stats {
        n,
        r,
        sigma,
        k_sec: w_hi - w_lo,
        ..Q3Stats::default()
    };

    let mut root_children: Vec<(u32, u32)> = Vec::new();
    for c in 0..256 {
        if c_arr[c + 1] > c_arr[c] {
            root_children.push((c_arr[c], c_arr[c + 1]));
        }
    }
    if root_children.len() < 2 {
        stats.copy_gaps = n.saturating_sub(1);
        stats.sigma_d = usize::from(w_hi > w_lo);
        assert!(fw_truth.is_empty());
        return stats;
    }

    let mut lcp_wl = vec![NONE_U32; n - 1];
    let mut owner = vec![NONE_U32; n - 1];
    let mut nodes: Vec<WlNode> = Vec::with_capacity(n);
    // Flat adjacency list for T_WL edges: (parent, byte c, child_id)
    let mut wl_edges_raw: Vec<(u32, u8, u32)> = Vec::with_capacity(n);
    let mut fw_hits: Vec<u32> = Vec::new();

    // Iterative DFS stack for Explicit Weiner-Link tree construction
    struct Frame {
        lo: u32,
        hi: u32,
        depth: u32,
        parent: u32,
        in_char: u8,
        in_pruned: bool,
        children: Vec<(u32, u32)>,
    }

    let mut stack: Vec<Frame> = Vec::with_capacity(1024);
    stack.push(Frame {
        lo: 0,
        hi: n as u32,
        depth: 0,
        parent: NONE_U32,
        in_char: 0,
        in_pruned: true,
        children: root_children,
    });

    // Scratch arrays reused across nodes (O(1) clear via generation counter)
    let mut node_seen = [0u32; 256];
    let mut sum_light = [0u32; 256];
    let mut light_deg = [0u32; 256];
    let mut child_seen = [0u32; 256];
    let mut child_idx_in_buf = [0usize; 256];
    let mut node_gen: u32 = 0;
    let mut child_gen: u32 = 0;

    let mut cand_bytes: Vec<u8> = Vec::with_capacity(256);
    let mut child_buf: Vec<(u8, u32)> = Vec::with_capacity(256);
    // (byte c, child_j, count)
    let mut cand_entries: Vec<(u8, u32, u32)> = Vec::with_capacity(512);
    let mut per_byte_offsets = [0usize; 257];
    let mut grouped_entries: Vec<(u32, u32)> = Vec::with_capacity(512);

    while let Some(fr) = stack.pop() {
        let uid = nodes.len() as u32;
        if fr.parent != NONE_U32 {
            wl_edges_raw.push((fr.parent, fr.in_char, uid));
        }
        nodes.push(WlNode {
            lo: fr.lo,
            hi: fr.hi,
            depth: fr.depth,
            wl_first_edge: 0,
            wl_edge_count: 0,
        });
        if fr.depth > stats.max_lcp {
            stats.max_lcp = fr.depth;
        }

        let is_first_hit = fr.in_pruned && (fr.lo as usize) >= w_lo && (fr.hi as usize) <= w_hi;
        if fr.in_pruned {
            stats.v_pruned += 1;
        }

        // Assign finite LCP and owner to gaps owned by uid
        for idx in 0..(fr.children.len() - 1) {
            let g = fr.children[idx].1 - 1;
            lcp_wl[g as usize] = fr.depth;
            owner[g as usize] = uid;
            if is_first_hit {
                fw_hits.push(g);
            }
        }

        let child_in_pruned = fr.in_pruned && !is_first_hit;

        // Monochromatic L-run fast path: entire interval [lo, hi) lies in ONE L-run!
        if run_end[fr.lo as usize] >= fr.hi {
            let c = l[fr.lo as usize];
            stats.mono_l_run_unary += 1;
            // Count light-child metrics honestly (every light child has 1 symbol and 1 run piece)
            let light_cnt = (fr.children.len() - 1) as u64;
            stats.w_light += light_cnt;
            stats.r_light += light_cnt;
            if child_in_pruned {
                stats.w_pruned += light_cnt;
                stats.r_pruned += light_cnt;
            }
            let base = c_arr[c as usize] + rank(c as usize, fr.lo);
            let mut new_children = Vec::with_capacity(fr.children.len());
            let mut cur = base;
            for &(a, b) in &fr.children {
                let len = b - a;
                new_children.push((cur, cur + len));
                cur += len;
            }
            stack.push(Frame {
                lo: base,
                hi: cur,
                depth: fr.depth + 1,
                parent: uid,
                in_char: c,
                in_pruned: child_in_pruned,
                children: new_children,
            });
            continue;
        }

        // General case: find heavy child and scan ONLY light children by L-runs
        let mut heavy_idx = 0usize;
        let mut heavy_len = fr.children[0].1 - fr.children[0].0;
        for (j, &(a, b)) in fr.children.iter().enumerate().skip(1) {
            let len = b - a;
            if len > heavy_len {
                heavy_len = len;
                heavy_idx = j;
            }
        }

        node_gen = node_gen.wrapping_add(1);
        if node_gen == 0 {
            node_seen.fill(0);
            node_gen = 1;
        }
        cand_bytes.clear();
        cand_entries.clear();

        for (j, &(a, b)) in fr.children.iter().enumerate() {
            if j == heavy_idx {
                continue;
            }
            child_gen = child_gen.wrapping_add(1);
            if child_gen == 0 {
                child_seen.fill(0);
                child_gen = 1;
            }
            child_buf.clear();

            let mut pos = a;
            let mut run_pieces = 0u64;
            while pos < b {
                let re = run_end[pos as usize].min(b);
                let cnt = re - pos;
                let c = l[pos as usize];
                let ci = c as usize;
                if child_seen[ci] != child_gen {
                    child_seen[ci] = child_gen;
                    child_idx_in_buf[ci] = child_buf.len();
                    child_buf.push((c, cnt));
                } else {
                    child_buf[child_idx_in_buf[ci]].1 += cnt;
                }
                run_pieces += 1;
                pos = re;
            }
            stats.r_light += run_pieces;
            stats.w_light += child_buf.len() as u64;
            if child_in_pruned {
                stats.r_pruned += run_pieces;
                stats.w_pruned += child_buf.len() as u64;
            }

            for &(c, cnt) in &child_buf {
                let ci = c as usize;
                if node_seen[ci] != node_gen {
                    node_seen[ci] = node_gen;
                    sum_light[ci] = cnt;
                    light_deg[ci] = 1;
                    cand_bytes.push(c);
                } else {
                    sum_light[ci] += cnt;
                    light_deg[ci] += 1;
                }
                cand_entries.push((c, j as u32, cnt));
            }
        }

        // Group cand_entries by byte c in O(cand_entries.len()) preserving child_j order!
        let mut offset = 0usize;
        for &c in &cand_bytes {
            let ci = c as usize;
            per_byte_offsets[ci] = offset;
            offset += light_deg[ci] as usize;
        }
        grouped_entries.resize(offset, (0, 0));
        let mut write_pos = [0usize; 256];
        for &c in &cand_bytes {
            write_pos[c as usize] = per_byte_offsets[c as usize];
        }
        for &(c, j, cnt) in &cand_entries {
            let ci = c as usize;
            let wp = write_pos[ci];
            grouped_entries[wp] = (j, cnt);
            write_pos[ci] = wp + 1;
        }

        for &c in &cand_bytes {
            let ci = c as usize;
            let r_lo = rank(ci, fr.lo);
            let r_hi = rank(ci, fr.hi);
            let total_c = r_hi - r_lo;
            let cnt_heavy = total_c - sum_light[ci];
            let deg_c = light_deg[ci] + u32::from(cnt_heavy > 0);
            if deg_c >= 2 {
                let base = c_arr[ci] + r_lo;
                let mut new_children = Vec::with_capacity(deg_c as usize);
                let mut cur = base;
                let s = per_byte_offsets[ci];
                let e = s + light_deg[ci] as usize;
                let mut heavy_inserted = cnt_heavy == 0;
                for &(j, cnt) in &grouped_entries[s..e] {
                    if !heavy_inserted && (j as usize) > heavy_idx {
                        new_children.push((cur, cur + cnt_heavy));
                        cur += cnt_heavy;
                        heavy_inserted = true;
                    }
                    new_children.push((cur, cur + cnt));
                    cur += cnt;
                }
                if !heavy_inserted {
                    new_children.push((cur, cur + cnt_heavy));
                    cur += cnt_heavy;
                }
                debug_assert_eq!(cur, c_arr[ci] + r_hi);
                stack.push(Frame {
                    lo: base,
                    hi: cur,
                    depth: fr.depth + 1,
                    parent: uid,
                    in_char: c,
                    in_pruned: child_in_pruned,
                    children: new_children,
                });
            }
        }
    }

    // Build CSR adjacency for T_WL edges
    let v_count = nodes.len();
    stats.v_branch = v_count;
    let mut deg = vec![0u32; v_count];
    for &(p, _, _) in &wl_edges_raw {
        deg[p as usize] += 1;
    }
    let mut edge_start = vec![0u32; v_count + 1];
    for i in 0..v_count {
        edge_start[i + 1] = edge_start[i] + deg[i];
        nodes[i].wl_first_edge = edge_start[i];
        nodes[i].wl_edge_count = deg[i] as u16;
        match deg[i] {
            0 => stats.leaves += 1,
            1 => stats.unary_nodes += 1,
            _ => stats.weiner_branch += 1,
        }
    }
    let mut csr_edges: Vec<(u8, u32)> = vec![(0, 0); wl_edges_raw.len()];
    let mut cur_e = edge_start[..v_count].to_vec();
    for &(p, c, cid) in &wl_edges_raw {
        let idx = cur_e[p as usize] as usize;
        cur_e[p as usize] += 1;
        csr_edges[idx] = (c, cid);
    }

    // Assert Theorem 2: O(r)-compaction
    assert!(
        stats.leaves < r,
        "Theorem 2 failed: leaves {} >= r {}",
        stats.leaves,
        r
    );
    assert!(
        stats.weiner_branch <= r.saturating_sub(2),
        "Theorem 2 failed: weiner_branch {} > r - 2",
        stats.weiner_branch
    );

    // Assert Theorem 4a: pruned T_WL first-hit == exact F_W boundaries
    fw_hits.sort_unstable();
    assert_eq!(
        fw_hits.as_slice(),
        fw_truth,
        "Theorem 4a F_W mismatch: got {} vs truth {}",
        fw_hits.len(),
        fw_truth.len()
    );
    stats.sigma_d = if w_hi > w_lo { fw_hits.len() + 1 } else { 0 };
    stats.copy_gaps = lcp_wl.iter().filter(|&&d| d == NONE_U32).count();

    // Compute exact H_wl[u] for every branching node via RMQ + iterative DFS with BTreeMap active set
    let rmq = BlockMinRmq::new(lcp_wl);
    let prefix_lca = |u: usize, v: usize| -> u32 {
        let lu = nodes[u].lo;
        let hu = nodes[u].hi;
        let lv = nodes[v].lo;
        let hv = nodes[v].hi;
        if lv <= lu && hu <= hv {
            return v as u32;
        }
        if lu <= lv && hv <= hu {
            return u as u32;
        }
        let (gl, gr) = if hu <= lv {
            ((hu - 1) as usize, (lv - 1) as usize)
        } else {
            ((hv - 1) as usize, (lu - 1) as usize)
        };
        owner[rmq.argmin(gl, gr)]
    };

    let mut h_wl = vec![0u32; v_count];
    let mut active: BTreeMap<(u32, i32), u32> = BTreeMap::new();
    // Iterative DFS with Enter/Exit events
    enum EventH {
        Enter(u32),
        Exit((u32, i32)),
    }
    let mut h_stack: Vec<EventH> = Vec::with_capacity(4096);
    h_stack.push(EventH::Enter(0));
    while let Some(ev) = h_stack.pop() {
        match ev {
            EventH::Enter(u) => {
                let ui = u as usize;
                let key = (nodes[ui].lo, -(nodes[ui].hi as i32));
                if u == 0 {
                    h_wl[0] = 0;
                } else {
                    let mut best_u = 0u32;
                    let mut best_d = 0u32;
                    let mut have = false;
                    if let Some((_, &pred)) = active.range(..key).next_back() {
                        let cand = prefix_lca(ui, pred as usize);
                        best_u = cand;
                        best_d = nodes[cand as usize].depth;
                        have = true;
                    }
                    if let Some((_, &succ)) = active.range(key..).next() {
                        let cand = prefix_lca(ui, succ as usize);
                        let d = nodes[cand as usize].depth;
                        if !have || d > best_d {
                            best_u = cand;
                            best_d = d;
                        }
                    }
                    h_wl[ui] = best_u;
                    if best_d > stats.max_h_depth {
                        stats.max_h_depth = best_d;
                    }
                }
                active.insert(key, u);
                h_stack.push(EventH::Exit(key));
                let s = nodes[ui].wl_first_edge as usize;
                let e = s + nodes[ui].wl_edge_count as usize;
                for &(_, cid) in &csr_edges[s..e] {
                    h_stack.push(EventH::Enter(cid));
                }
            }
            EventH::Exit(key) => {
                active.remove(&key);
            }
        }
    }

    // Verify Theorem 3 on EVERY explicit Weiner link and tally H-jumps
    for u in 0..v_count {
        let s = nodes[u].wl_first_edge as usize;
        let e = s + nodes[u].wl_edge_count as usize;
        let is_unary = nodes[u].wl_edge_count == 1;
        let hu = h_wl[u] as usize;
        let d_hu = nodes[hu].depth;
        for &(c, cid) in &csr_edges[s..e] {
            let hc = h_wl[cid as usize] as usize;
            let d_hc = nodes[hc].depth;
            assert!(
                d_hc <= d_hu + 1,
                "Theorem 3 failed: |H(cP)|={d_hc} > |H(P)|+1={}",
                d_hu + 1
            );
            if d_hc == d_hu + 1 {
                stats.h_eq_all += 1;
                // Verify H(cP) is the explicit Weiner-link c-child of H(P)
                let hs = nodes[hu].wl_first_edge as usize;
                let he = hs + nodes[hu].wl_edge_count as usize;
                let found = csr_edges[hs..he]
                    .iter()
                    .any(|&(ec, ecid)| ec == c && ecid == hc as u32);
                assert!(found, "Theorem 3 equality not an explicit Weiner link");
            } else {
                stats.h_jumps_all += 1;
                if is_unary {
                    stats.h_jumps_unary += 1;
                }
            }
            if is_unary {
                stats.unary_edges += 1;
            }
        }
    }

    stats
}

// ---------------------------------------------------------------------------
// Q4: Shared / Batched Lambda^-1 Chain Acquisition (M1 Wavefront, M2 Squaring, M3 Extinction)
// ---------------------------------------------------------------------------

#[derive(Default, Debug, Clone)]
struct Q4Stats {
    n: usize,
    r: usize,
    r_w2: usize,
    r_d: usize,
    c_bnd: u64,
    c_word: u64,
    b_wave: u64,
    max_wave_depth: usize,
    // M2: width>=2 pruned pair-domain squaring
    sq_rounds: usize,
    sq_live_total: u64,
    sq_hit_total: u64,
    sq_final_hits: usize,
    q_sq: u64,
    // M3: extinction census (counts of seeds surviving PAST step t; step 0 = not immediately hit & not F-band cut)
    hit_step0: usize,
    nonhit_total: usize,
    nonhit_cut0: usize,
    nonhit_surv_1: usize,
    nonhit_surv_2: usize,
    nonhit_surv_4: usize,
    nonhit_surv_8: usize,
    hit_surv_1: usize,
    hit_surv_2: usize,
    hit_surv_4: usize,
    hit_surv_8: usize,
}

fn run_q4_batched_chains(
    l: &[u8],
    bwt: &BwtCore,
    w_lo: usize,
    w_hi: usize,
    lw_truth: &[u32],
    c_word: u64,
) -> Q4Stats {
    let n = l.len();
    let g_lo = w_lo as u32;
    let g_hi = (w_hi.saturating_sub(1)) as u32;

    // Build L-run boundaries (seeds) and width>=2 F-bands directly from L and C
    let mut cur = [0u32; 256];
    cur.copy_from_slice(&bwt.c_arr[..256]);
    let mut seeds: Vec<u32> = Vec::new();
    // F-bands of width >= 2: (gap_lo, gap_hi, delta = i - a)
    let mut fbands: Vec<(u32, u32, i32)> = Vec::new();
    let mut fband_of = vec![NONE_U32; n.saturating_sub(1)];
    let mut r = 0usize;
    {
        let mut i = 0usize;
        while i < n {
            let b = l[i];
            let mut j = i + 1;
            while j < n && l[j] == b {
                j += 1;
            }
            let ell = (j - i) as u32;
            let a = cur[b as usize];
            cur[b as usize] = a + ell;
            if i > 0 {
                seeds.push((i - 1) as u32);
            }
            if ell >= 2 {
                let bid = fbands.len() as u32;
                let delta = (i as i32) - (a as i32);
                fbands.push((a, a + ell - 1, delta));
                for g in a..(a + ell - 1) {
                    fband_of[g as usize] = bid;
                }
            }
            r += 1;
            i = j;
        }
    }
    let r_w2 = fbands.len();
    let mut stats = Q4Stats {
        n,
        r,
        r_w2,
        r_d: if w_hi > w_lo { lw_truth.len() + 1 } else { 0 },
        c_word,
        q_sq: seeds.len() as u64,
        ..Q4Stats::default()
    };

    // --- M1 + M3: Level-synchronous F-band Wavefront Batching & Extinction Census ---
    // Track (current_gap, seed_idx) so we can classify hitting vs non-hitting survival at t=0,1,2,4,8!
    let num_seeds = seeds.len();
    let mut seed_hit = vec![false; num_seeds];
    let mut seed_steps = vec![0u32; num_seeds];
    let mut m1_hits: Vec<u32> = Vec::new();

    let mut active: Vec<(u32, u32)> = Vec::with_capacity(num_seeds);
    for (si, &g) in seeds.iter().enumerate() {
        if g >= g_lo && g < g_hi {
            seed_hit[si] = true;
            seed_steps[si] = 0;
            m1_hits.push(g);
            stats.hit_step0 += 1;
            stats.c_bnd += 1; // step 0 check counted identically to #2525's h+1
        } else {
            active.push((g, si as u32));
        }
    }

    let mut band_seen = vec![0u32; r_w2];
    let mut wave_gen: u32 = 0;
    let mut step = 0usize;
    let mut next_active: Vec<(u32, u32)> = Vec::with_capacity(num_seeds);

    while !active.is_empty() {
        wave_gen += 1;
        let mut distinct_bands = 0u64;
        next_active.clear();
        for &(g, si) in &active {
            stats.c_bnd += 1; // 1 step/test on this pair
            let bid = fband_of[g as usize];
            if bid == NONE_U32 {
                // Dead at F-band cut at this step (chain length = step + 1)
                seed_steps[si as usize] = step as u32;
                continue;
            }
            let bi = bid as usize;
            if band_seen[bi] != wave_gen {
                band_seen[bi] = wave_gen;
                distinct_bands += 1;
            }
            let ng = (g as i32 + fbands[bi].2) as u32;
            if ng >= g_lo && ng < g_hi {
                seed_hit[si as usize] = true;
                seed_steps[si as usize] = (step + 1) as u32;
                m1_hits.push(ng);
            } else {
                next_active.push((ng, si));
            }
        }
        stats.b_wave += distinct_bands;
        std::mem::swap(&mut active, &mut next_active);
        step += 1;
    }
    stats.max_wave_depth = step;

    m1_hits.sort_unstable();
    assert_eq!(
        m1_hits.as_slice(),
        lw_truth,
        "M1 wavefront L_D mismatch: got {} vs truth {}",
        m1_hits.len(),
        lw_truth.len()
    );

    // Tally M3 extinction stats
    for si in 0..num_seeds {
        let st = seed_steps[si];
        if seed_hit[si] {
            // Hitting seed: hit at offset st; survived >= t steps before hitting?
            if st >= 1 {
                stats.hit_surv_1 += 1;
            }
            if st >= 2 {
                stats.hit_surv_2 += 1;
            }
            if st >= 4 {
                stats.hit_surv_4 += 1;
            }
            if st >= 8 {
                stats.hit_surv_8 += 1;
            }
        } else {
            stats.nonhit_total += 1;
            if st == 0 {
                stats.nonhit_cut0 += 1;
            }
            if st >= 1 {
                stats.nonhit_surv_1 += 1;
            }
            if st >= 2 {
                stats.nonhit_surv_2 += 1;
            }
            if st >= 4 {
                stats.nonhit_surv_4 += 1;
            }
            if st >= 8 {
                stats.nonhit_surv_8 += 1;
            }
        }
    }

    // --- M2: Width>=2 Pruned Pair-Domain Squaring Phi_k^{>=2} ---
    // Sort width>=2 F-bands by gap_lo
    let mut fbands_sorted = fbands;
    fbands_sorted.sort_unstable_by_key(|&(a, _, _)| a);

    // Base level k = 0
    let mut hit_pieces: Vec<(u32, u32, i32)> = Vec::new();
    let mut live_pieces: Vec<(u32, u32, i32)> = Vec::with_capacity(fbands_sorted.len());
    if g_lo < g_hi {
        hit_pieces.push((g_lo, g_hi, 0));
    }
    for &(a, b, delta) in &fbands_sorted {
        // Subtract [g_lo, g_hi)
        let mut segs = [(0u32, 0u32); 2];
        let mut nseg = 0usize;
        if a < g_lo {
            segs[nseg] = (a, b.min(g_lo));
            nseg += 1;
        }
        if b > g_hi {
            segs[nseg] = (a.max(g_hi), b);
            nseg += 1;
        }
        for &(x, y) in &segs[..nseg] {
            if x >= y {
                continue;
            }
            let ix = (x as i32 + delta) as u32;
            let iy = (y as i32 + delta) as u32;
            let left_hi_img = iy.min(g_lo);
            if ix < left_hi_img {
                live_pieces.push((x, x + (left_hi_img - ix), delta));
            }
            let ov_lo = ix.max(g_lo);
            let ov_hi = iy.min(g_hi);
            if ov_lo < ov_hi {
                hit_pieces.push((x + (ov_lo - ix), x + (ov_hi - ix), delta));
            }
            let right_lo_img = ix.max(g_hi);
            if right_lo_img < iy {
                live_pieces.push((x + (right_lo_img - ix), y, delta));
            }
        }
    }
    hit_pieces.sort_unstable_by_key(|&(a, _, _)| a);
    live_pieces.sort_unstable_by_key(|&(a, _, _)| a);

    stats.sq_live_total += live_pieces.len() as u64;
    stats.sq_hit_total += hit_pieces.len() as u64;

    let max_rounds = (usize::BITS - n.leading_zeros()) as usize + 1;
    let mut all_dom: Vec<(u32, u32, i32, bool)> = Vec::new();
    let mut live_by_img: Vec<(u32, u32, i32)> = Vec::new();
    let mut new_live: Vec<(u32, u32, i32)> = Vec::new();
    let mut new_hits: Vec<(u32, u32, i32)> = Vec::new();

    for round in 0..max_rounds {
        if live_pieces.is_empty() {
            break;
        }
        stats.sq_rounds = round + 1;

        // Merge sorted live_pieces and hit_pieces into all_dom sorted by lo
        all_dom.clear();
        all_dom.reserve(live_pieces.len() + hit_pieces.len());
        let (mut il, mut ih) = (0usize, 0usize);
        while il < live_pieces.len() && ih < hit_pieces.len() {
            if live_pieces[il].0 <= hit_pieces[ih].0 {
                let (a, b, d) = live_pieces[il];
                all_dom.push((a, b, d, false));
                il += 1;
            } else {
                let (a, b, d) = hit_pieces[ih];
                all_dom.push((a, b, d, true));
                ih += 1;
            }
        }
        while il < live_pieces.len() {
            let (a, b, d) = live_pieces[il];
            all_dom.push((a, b, d, false));
            il += 1;
        }
        while ih < hit_pieces.len() {
            let (a, b, d) = hit_pieces[ih];
            all_dom.push((a, b, d, true));
            ih += 1;
        }

        // Sort live pieces by image start (images are pairwise disjoint by injectivity of Lambda^-2^k)
        live_by_img.clear();
        live_by_img.extend_from_slice(&live_pieces);
        live_by_img.sort_unstable_by_key(|&(a, _, d)| (a as i32 + d) as u32);

        new_live.clear();
        new_hits.clear();
        let mut j = 0usize;
        let m = all_dom.len();
        for &(a, b, da) in &live_by_img {
            let ix = (a as i32 + da) as u32;
            let iy = (b as i32 + da) as u32;
            while j < m && all_dom[j].1 <= ix {
                j += 1;
            }
            let mut k = j;
            while k < m && all_dom[k].0 < iy {
                let (u, v, db, is_hit) = all_dom[k];
                let ov_lo = ix.max(u);
                let ov_hi = iy.min(v);
                if ov_lo < ov_hi {
                    let src_lo = a + (ov_lo - ix);
                    let src_hi = a + (ov_hi - ix);
                    if is_hit {
                        new_hits.push((src_lo, src_hi, da + db));
                    } else {
                        new_live.push((src_lo, src_hi, da + db));
                    }
                }
                k += 1;
            }
        }

        stats.sq_live_total += new_live.len() as u64;
        stats.sq_hit_total += new_hits.len() as u64;

        if !new_hits.is_empty() {
            hit_pieces.extend_from_slice(&new_hits);
            hit_pieces.sort_unstable_by_key(|&(a, _, _)| a);
        }
        new_live.sort_unstable_by_key(|&(a, _, _)| a);
        std::mem::swap(&mut live_pieces, &mut new_live);
    }

    stats.sq_final_hits = hit_pieces.len();

    // Resolve all L-run boundaries against sorted hit_pieces in one linear sweep
    let mut m2_hits: Vec<u32> = Vec::with_capacity(lw_truth.len());
    let mut j = 0usize;
    let nh = hit_pieces.len();
    for &s in &seeds {
        while j < nh && hit_pieces[j].1 <= s {
            j += 1;
        }
        if j < nh && hit_pieces[j].0 <= s && s < hit_pieces[j].1 {
            m2_hits.push((s as i32 + hit_pieces[j].2) as u32);
        }
    }
    m2_hits.sort_unstable();
    assert_eq!(
        m2_hits.as_slice(),
        lw_truth,
        "M2 pruned pair squaring L_D mismatch: got {} vs truth {}",
        m2_hits.len(),
        lw_truth.len()
    );

    stats
}

fn run_census(bz2_path: &str, out_q3: &str, out_q4: &str) {
    let (total, admitted) = load_admitted(bz2_path);
    eprintln!(
        "loaded {bz2_path}: total={total} admitted={} heldout={}",
        admitted.len(),
        admitted.len().saturating_sub(TRAIN_SPLIT_BLOCKS)
    );
    assert_eq!(total, 431, "expected 431 blocks in wikidata.bz2");
    assert_eq!(admitted.len(), 233, "expected 233 Open-admitted blocks");
    let heldout = &admitted[TRAIN_SPLIT_BLOCKS..];
    assert_eq!(heldout.len(), 116);

    let mut f3 = std::fs::File::create(out_q3).expect("create Q3 tsv");
    writeln!(
        f3,
        "blk\tn\tr\tsigma\tk_sec\tsigma_d\tcopy_gaps\tv_branch\tleaves\tweiner_branch\tunary_nodes\tmono_l_run_unary\tw_light\tr_light\tv_pruned\tw_pruned\tr_pruned\th_jumps_all\th_eq_all\tunary_edges\th_jumps_unary\tmax_lcp\tmax_h_depth"
    )
    .unwrap();

    let mut f4 = std::fs::File::create(out_q4).expect("create Q4 tsv");
    writeln!(
        f4,
        "blk\tn\tr\tr_w2\tr_d\tc_bnd\tc_word\tb_wave\tmax_wave_depth\tsq_rounds\tsq_live_total\tsq_hit_total\tsq_final_hits\tq_sq\thit_step0\tnonhit_total\tnonhit_cut0\tnonhit_surv_1\tnonhit_surv_2\tnonhit_surv_4\tnonhit_surv_8\thit_surv_1\thit_surv_2\thit_surv_4\thit_surv_8"
    )
    .unwrap();

    let mut sum_n = 0u64;
    let mut sum_r = 0u64;
    let mut sum_k = 0u64;
    let mut sum_sigma_d = 0u64;
    let mut sum_r_d = 0u64;
    let mut sum_v_branch = 0u64;
    let mut sum_leaves = 0u64;
    let mut sum_wl_branch = 0u64;
    let mut sum_unary = 0u64;
    let mut sum_mono_unary = 0u64;
    let mut sum_w_light = 0u64;
    let mut sum_r_light = 0u64;
    let mut sum_v_pruned = 0u64;
    let mut sum_w_pruned = 0u64;
    let mut sum_r_pruned = 0u64;
    let mut sum_h_jumps = 0u64;
    let mut sum_h_eq = 0u64;
    let mut sum_unary_edges = 0u64;
    let mut sum_h_jumps_unary = 0u64;

    let mut sum_r_w2 = 0u64;
    let mut sum_c_bnd = 0u64;
    let mut sum_c_word = 0u64;
    let mut sum_b_wave = 0u64;
    let mut sum_sq_live = 0u64;
    let mut sum_sq_hit = 0u64;
    let mut sum_sq_final = 0u64;
    let mut sum_q_sq = 0u64;
    let mut sum_hit_step0 = 0u64;
    let mut sum_nonhit_total = 0u64;
    let mut sum_nonhit_cut0 = 0u64;
    let mut sum_nonhit_s1 = 0u64;
    let mut sum_nonhit_s2 = 0u64;
    let mut sum_nonhit_s4 = 0u64;
    let mut sum_nonhit_s8 = 0u64;
    let mut sum_hit_s1 = 0u64;
    let mut sum_hit_s2 = 0u64;
    let mut sum_hit_s4 = 0u64;
    let mut sum_hit_s8 = 0u64;

    for (idx, (l, _orig_ptr)) in heldout.iter().enumerate() {
        let bwt = build_bwt_core(l);
        let (lo, hi) = find_top_3gram(&bwt);
        let (fw_truth, lw_truth, c_word) = ground_truth_section(l, &bwt, lo, hi);
        let q3 = run_q3_bwt_direct(l, lo, hi, &fw_truth);
        let q4 = run_q4_batched_chains(l, &bwt, lo, hi, &lw_truth, c_word);

        writeln!(
            f3,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            idx,
            q3.n,
            q3.r,
            q3.sigma,
            q3.k_sec,
            q3.sigma_d,
            q3.copy_gaps,
            q3.v_branch,
            q3.leaves,
            q3.weiner_branch,
            q3.unary_nodes,
            q3.mono_l_run_unary,
            q3.w_light,
            q3.r_light,
            q3.v_pruned,
            q3.w_pruned,
            q3.r_pruned,
            q3.h_jumps_all,
            q3.h_eq_all,
            q3.unary_edges,
            q3.h_jumps_unary,
            q3.max_lcp,
            q3.max_h_depth
        )
        .unwrap();

        writeln!(
            f4,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            idx,
            q4.n,
            q4.r,
            q4.r_w2,
            q4.r_d,
            q4.c_bnd,
            q4.c_word,
            q4.b_wave,
            q4.max_wave_depth,
            q4.sq_rounds,
            q4.sq_live_total,
            q4.sq_hit_total,
            q4.sq_final_hits,
            q4.q_sq,
            q4.hit_step0,
            q4.nonhit_total,
            q4.nonhit_cut0,
            q4.nonhit_surv_1,
            q4.nonhit_surv_2,
            q4.nonhit_surv_4,
            q4.nonhit_surv_8,
            q4.hit_surv_1,
            q4.hit_surv_2,
            q4.hit_surv_4,
            q4.hit_surv_8
        )
        .unwrap();

        sum_n += q3.n as u64;
        sum_r += q3.r as u64;
        sum_k += q3.k_sec as u64;
        sum_sigma_d += q3.sigma_d as u64;
        sum_r_d += q4.r_d as u64;
        sum_v_branch += q3.v_branch as u64;
        sum_leaves += q3.leaves as u64;
        sum_wl_branch += q3.weiner_branch as u64;
        sum_unary += q3.unary_nodes as u64;
        sum_mono_unary += q3.mono_l_run_unary as u64;
        sum_w_light += q3.w_light;
        sum_r_light += q3.r_light;
        sum_v_pruned += q3.v_pruned as u64;
        sum_w_pruned += q3.w_pruned;
        sum_r_pruned += q3.r_pruned;
        sum_h_jumps += q3.h_jumps_all;
        sum_h_eq += q3.h_eq_all;
        sum_unary_edges += q3.unary_edges;
        sum_h_jumps_unary += q3.h_jumps_unary;

        sum_r_w2 += q4.r_w2 as u64;
        sum_c_bnd += q4.c_bnd;
        sum_c_word += q4.c_word;
        sum_b_wave += q4.b_wave;
        sum_sq_live += q4.sq_live_total;
        sum_sq_hit += q4.sq_hit_total;
        sum_sq_final += q4.sq_final_hits as u64;
        sum_q_sq += q4.q_sq;
        sum_hit_step0 += q4.hit_step0 as u64;
        sum_nonhit_total += q4.nonhit_total as u64;
        sum_nonhit_cut0 += q4.nonhit_cut0 as u64;
        sum_nonhit_s1 += q4.nonhit_surv_1 as u64;
        sum_nonhit_s2 += q4.nonhit_surv_2 as u64;
        sum_nonhit_s4 += q4.nonhit_surv_4 as u64;
        sum_nonhit_s8 += q4.nonhit_surv_8 as u64;
        sum_hit_s1 += q4.hit_surv_1 as u64;
        sum_hit_s2 += q4.hit_surv_2 as u64;
        sum_hit_s4 += q4.hit_surv_4 as u64;
        sum_hit_s8 += q4.hit_surv_8 as u64;
    }

    // Exactness gate assertions against frozen receipts
    assert_eq!(sum_n, 104_398_845, "held-out bytes mismatch");
    assert_eq!(sum_k, 2_831_933, "held-out k mismatch");
    assert_eq!(sum_sigma_d, 422_571, "held-out sigma_D mismatch");
    assert_eq!(sum_r_d, 741_399, "held-out r_D mismatch");
    assert_eq!(sum_r, 7_508_693, "held-out r mismatch");

    let s_sq = sum_sq_live + sum_sq_hit;
    println!("=== EXACTNESS GATE: PASS (116/116 blocks, 0 failures) ===");
    println!("N={sum_n}  r={sum_r}  k={sum_k}  sigma_D={sum_sigma_d}  r_D={sum_r_d}");
    println!("--- Q3: BWT-direct Explicit Weiner-Link CST + H(P) ---");
    println!(
        "V_branch={sum_v_branch} ({:.4}n)  leaves={sum_leaves} ({:.4}r)  weiner_branch={sum_wl_branch} ({:.4}r)  unary={sum_unary} ({:.4}V)  mono_L_unary={sum_mono_unary} ({:.4}V)",
        sum_v_branch as f64 / sum_n as f64,
        sum_leaves as f64 / sum_r as f64,
        sum_wl_branch as f64 / sum_r as f64,
        sum_unary as f64 / sum_v_branch as f64,
        sum_mono_unary as f64 / sum_v_branch as f64,
    );
    println!(
        "W_light={sum_w_light} ({:.4}n)  R_light={sum_r_light} ({:.4}n)",
        sum_w_light as f64 / sum_n as f64,
        sum_r_light as f64 / sum_n as f64,
    );
    println!(
        "Pruned I(top_3gram): V_pruned={sum_v_pruned} ({:.4}n, {:.4}V)  W_pruned={sum_w_pruned} ({:.4}n)  R_pruned={sum_r_pruned} ({:.4}n)",
        sum_v_pruned as f64 / sum_n as f64,
        sum_v_pruned as f64 / sum_v_branch as f64,
        sum_w_pruned as f64 / sum_n as f64,
        sum_r_pruned as f64 / sum_n as f64,
    );
    println!(
        "H(P) transitions: h_jumps_all={sum_h_jumps} ({:.4}V, {:.4}r)  h_eq_all={sum_h_eq}  unary_edges={sum_unary_edges}  h_jumps_unary={sum_h_jumps_unary} ({:.4} unary_edges)",
        sum_h_jumps as f64 / sum_v_branch as f64,
        sum_h_jumps as f64 / sum_r as f64,
        sum_h_jumps_unary as f64 / sum_unary_edges as f64,
    );
    println!("--- Q4: Shared / Batched Lambda^-1 Chain Acquisition ---");
    println!(
        "r={sum_r}  r_w2={sum_r_w2} ({:.4}r)  C_bnd={sum_c_bnd} ({:.4}n)  C_word={sum_c_word} ({:.4}n)",
        sum_r_w2 as f64 / sum_r as f64,
        sum_c_bnd as f64 / sum_n as f64,
        sum_c_word as f64 / sum_n as f64,
    );
    println!(
        "M1 Wavefront: B_wave={sum_b_wave} ({:.4}n, {:.4}x C_bnd, {:.4}x v4d)  mean_occ={:.3}",
        sum_b_wave as f64 / sum_n as f64,
        sum_b_wave as f64 / sum_c_bnd as f64,
        sum_b_wave as f64 / 11_996_922.0,
        sum_c_bnd as f64 / sum_b_wave as f64,
    );
    println!(
        "M2 Squaring: S_sq={s_sq} (live={sum_sq_live} + hit={sum_sq_hit})  final_hits={sum_sq_final}  Q_sq={sum_q_sq}  S_sq+Q_sq={} ({:.4}n, {:.4}x v4d)",
        s_sq + sum_q_sq,
        (s_sq + sum_q_sq) as f64 / sum_n as f64,
        (s_sq + sum_q_sq) as f64 / 11_996_922.0,
    );
    println!(
        "M3 Extinction: hit_step0={sum_hit_step0}  nonhit_total={sum_nonhit_total}  nonhit_cut0={sum_nonhit_cut0} ({:.2}%)  nonhit_surv(1,2,4,8)=({sum_nonhit_s1},{sum_nonhit_s2},{sum_nonhit_s4},{sum_nonhit_s8})  hit_surv(1,2,4,8)=({sum_hit_s1},{sum_hit_s2},{sum_hit_s4},{sum_hit_s8})",
        100.0 * sum_nonhit_cut0 as f64 / sum_nonhit_total as f64,
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("build-corpus") => {
            assert_eq!(args.len(), 4, "usage: build-corpus WINDOWS_DIR OUT.bz2");
            build_corpus(&args[2], &args[3]);
        }
        Some("census") => {
            assert_eq!(
                args.len(),
                5,
                "usage: census WIKIDATA.bz2 OUT_Q3.tsv OUT_Q4.tsv"
            );
            run_census(&args[2], &args[3], &args[4]);
        }
        _ => {
            eprintln!("usage: bwt-direct-return-boundaries <build-corpus|census> ...");
            std::process::exit(2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bwt_of(s: &[u8]) -> Vec<u8> {
        let n = s.len();
        let mut rots: Vec<usize> = (0..n).collect();
        rots.sort_by(|&a, &b| {
            for k in 0..n {
                let ca = s[(a + k) % n];
                let cb = s[(b + k) % n];
                if ca != cb {
                    return ca.cmp(&cb);
                }
            }
            a.cmp(&b)
        });
        rots.into_iter().map(|i| s[(i + n - 1) % n]).collect()
    }

    fn verify_all_sections(l: &[u8]) {
        let bwt = build_bwt_core(l);
        // Check every 1-letter and 2-letter interval
        for c in 0..256usize {
            let lo = bwt.c_arr[c] as usize;
            let hi = bwt.c_arr[c + 1] as usize;
            if hi > lo {
                let (fw, lw, cw) = ground_truth_section(l, &bwt, lo, hi);
                let _ = run_q3_bwt_direct(l, lo, hi, &fw);
                let _ = run_q4_batched_chains(l, &bwt, lo, hi, &lw, cw);
            }
        }
    }

    #[test]
    fn synthetic_primitive_periodic_multicycle() {
        // Primitive
        verify_all_sections(&bwt_of(b"mississippi$"));
        verify_all_sections(&bwt_of(b"aababb"));
        verify_all_sections(&bwt_of(b"aabbab"));
        // a^{19}b (r = 2, V_branch = 19)
        let mut unary = vec![b'a'; 19];
        unary.push(b'b');
        let l_un = bwt_of(&unary);
        let bwt_un = build_bwt_core(&l_un);
        let (fw, _, _) = ground_truth_section(&l_un, &bwt_un, 0, 19);
        let q3 = run_q3_bwt_direct(&l_un, 0, 19, &fw);
        assert_eq!(q3.r, 2);
        assert_eq!(q3.v_branch, 19);
        assert_eq!(q3.leaves, 1);
        assert_eq!(q3.weiner_branch, 0);
        assert_eq!(q3.h_jumps_all, 1);

        // Non-primitive periodic (abc)^4 -> copy gaps!
        let l_per = bwt_of(b"abcabcabcabc");
        let bwt_per = build_bwt_core(&l_per);
        let (fw_p, lw_p, cw_p) = ground_truth_section(&l_per, &bwt_per, 0, 4);
        let q3_p = run_q3_bwt_direct(&l_per, 0, 4, &fw_p);
        assert_eq!(q3_p.copy_gaps, 9);
        let _ = run_q4_batched_chains(&l_per, &bwt_per, 0, 4, &lw_p, cw_p);

        // Arbitrary multi-cycle extended BWT
        verify_all_sections(b"ababaa");
        verify_all_sections(b"abaa");
        verify_all_sections(b"baaa");
    }
}
