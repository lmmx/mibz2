//! Dense-corpora composition-tree context selection census
//! (`permutation-product-discovery--dense-composition-tree-census`).
//!
//! Pure structural counts and exactness checks only; zero timing, zero consumer benchmark.
//!
//! Usage:
//!   dense-composition-tree-census build-wikidata WINDOWS_DIR OUT.bz2
//!   dense-composition-tree-census selftest
//!   dense-composition-tree-census census --docs PATH --src PATH --json PATH --wikidata PATH --out-dir DIR
#![forbid(unsafe_code)]
#![allow(clippy::needless_range_loop)]

use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, BLOCK_MAGIC};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{combine, decode_block, mtf, Kernels, Scratch};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

const TRAIN_SPLIT_WIKIDATA: usize = 117;
const MIN_EXHAUSTIVE_K: usize = 64;
const RARE_TOP_M: usize = 100;
const GREEDY_POOL_SIZE: usize = 256;
const MULTI_MS: &[usize] = &[2, 4, 8, 16, 32, 64];

const EXPECTED_SHA_DOCS: &str = "ae6b9f59478b92f306e394eb1a8b36c45a20cd15dfbdf24fcd5ee0eebc5b2c8a";
const EXPECTED_SHA_SRC: &str = "dd3329e28b2e2a1c4abfbac743a574ae039bfe9f13988312e13ecd761dcbc05b";
const EXPECTED_SHA_JSON: &str = "d87064ec66834ff4733fe0f62644111a5259c3e64f07b1a459957804e357f657";
const EXPECTED_SHA_WIKI: &str = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915";

// ---------------------------------------------------------------------------
// Minimal pure-Rust SHA-256 (FIPS 180-4) for self-contained corpus pin checks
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
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    let mut w = [0u32; 64];
    for chunk in msg.as_chunks::<64>().0 {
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
    let mut out = String::with_capacity(64);
    for word in h {
        out.push_str(&format!("{word:08x}"));
    }
    out
}

// ---------------------------------------------------------------------------
// Corpus builder (exact reproduction of bench/wikidata.py / windows.rs)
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

fn build_wikidata_corpus(windows_dir: &str, out_path: &str) {
    let names = [
        "w00", "w01", "w02", "w03", "w04", "w05", "w06", "w07", "w08", "w09", "w10", "w11",
    ];
    let mut out_bytes = Vec::new();
    let mut total_blocks = 0usize;
    let mut total_raw = 0usize;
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
                    total_raw += want.len();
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
        // End-of-stream magic 0x177245385090 + combined CRC
        let combined = combine(blocks.iter().map(|b| b.2));
        w.put(0x177245, 24);
        w.put(0x385090, 24);
        w.put(combined as u64, 32);
        out_bytes.extend_from_slice(&w.finish());
        total_blocks += blocks.len();
    }
    let got_sha = sha256_hex(&out_bytes);
    assert_eq!(
        got_sha, EXPECTED_SHA_WIKI,
        "wikidata.bz2 SHA-256 mismatch: got {got_sha}, expected {EXPECTED_SHA_WIKI}"
    );
    std::fs::write(out_path, &out_bytes).expect("write wikidata.bz2");
    println!(
        "built {out_path}: {total_blocks} blocks, {total_raw} raw B, {} bz2 B, sha256={got_sha}",
        out_bytes.len()
    );
}

// ---------------------------------------------------------------------------
// Block loading and BWT geometry
// ---------------------------------------------------------------------------

struct RawBlock {
    idx: usize,
    orig_ptr: usize,
    l: Vec<u8>,
    counts: [usize; 256],
    r_orig: usize,
    open_admitted: bool,
}

fn load_blocks(path: &str, expected_sha: Option<&str>, open_only_heldout: bool) -> Vec<RawBlock> {
    let data = std::fs::read(path).unwrap_or_else(|e| panic!("read {path}: {e}"));
    let got = sha256_hex(&data);
    if let Some(exp) = expected_sha {
        assert_eq!(
            got, exp,
            "{path}: SHA-256 mismatch: got {got}, expected {exp}"
        );
    }
    let kernels = Kernels::detect();
    let mut scanner = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts_u32 = [0u32; 256];
    let mut all = Vec::new();
    let mut raw_idx = 0usize;
    while let Event::Block { symbols: b, .. } =
        scanner.next(std::mem::take(&mut syms)).expect("scan bz2")
    {
        mtf::mtf(&b, &mut ll, &mut counts_u32, kernels).expect("mtf");
        let n = ll.len();
        let orig_ptr = b.orig_ptr as usize;
        syms = b.syms;
        let idx = raw_idx;
        raw_idx += 1;
        if n < 1024 {
            continue;
        }
        let mut counts = [0usize; 256];
        for c in 0..256 {
            counts[c] = counts_u32[c] as usize;
        }
        let mut r_orig = 1usize;
        for i in 1..n {
            if ll[i] != ll[i - 1] {
                r_orig += 1;
            }
        }
        let open_admitted = r_orig * 64 >= n && r_orig * 100 < 21 * n;
        all.push(RawBlock {
            idx,
            orig_ptr,
            l: ll.clone(),
            counts,
            r_orig,
            open_admitted,
        });
    }
    if open_only_heldout {
        let open_blocks: Vec<RawBlock> = all.into_iter().filter(|b| b.open_admitted).collect();
        assert!(
            open_blocks.len() > TRAIN_SPLIT_WIKIDATA,
            "expected > {TRAIN_SPLIT_WIKIDATA} open blocks, got {}",
            open_blocks.len()
        );
        open_blocks.into_iter().skip(TRAIN_SPLIT_WIKIDATA).collect()
    } else {
        all
    }
}

/// Block-RMQ over `lcp[0..n]` with block size 16 (~3.6 MB for 900 KB block, O(1) query).
struct BlockRmq {
    lcp: Vec<u32>,
    block_st: Vec<Vec<u32>>,
}

impl BlockRmq {
    const B: usize = 16;

    fn new(lcp: Vec<u32>) -> Self {
        let n = lcp.len();
        let nb = n.div_ceil(Self::B).max(1);
        let mut level0 = vec![u32::MAX; nb];
        for b in 0..nb {
            let s = b * Self::B;
            let e = (s + Self::B).min(n);
            let mut m = u32::MAX;
            for &v in &lcp[s..e] {
                if v < m {
                    m = v;
                }
            }
            level0[b] = m;
        }
        let mut st = vec![level0];
        let mut k = 1usize;
        while (1usize << k) <= nb {
            let prev = &st[k - 1];
            let half = 1usize << (k - 1);
            let len = nb + 1 - (1usize << k);
            let mut cur = Vec::with_capacity(len);
            for i in 0..len {
                cur.push(prev[i].min(prev[i + half]));
            }
            st.push(cur);
            k += 1;
        }
        Self { lcp, block_st: st }
    }

    /// Returns `min_{u in [lo, hi]} lcp[u]`. Requires `lo <= hi < lcp.len()`.
    #[inline]
    fn min_inclusive(&self, lo: usize, hi: usize) -> u32 {
        debug_assert!(lo <= hi && hi < self.lcp.len());
        let bl = lo / Self::B;
        let br = hi / Self::B;
        if bl == br {
            let mut m = u32::MAX;
            for &v in &self.lcp[lo..=hi] {
                if v < m {
                    m = v;
                }
            }
            return m;
        }
        let mut m = u32::MAX;
        let left_end = (bl + 1) * Self::B;
        for &v in &self.lcp[lo..left_end] {
            if v < m {
                m = v;
            }
        }
        let right_start = br * Self::B;
        for &v in &self.lcp[right_start..=hi] {
            if v < m {
                m = v;
            }
        }
        if bl < br - 1 {
            let a = bl + 1;
            let b = br - 1;
            let span = b - a + 1;
            let k = (usize::BITS - 1 - span.leading_zeros()) as usize;
            let bm = self.block_st[k][a].min(self.block_st[k][b + 1 - (1usize << k)]);
            if bm < m {
                m = bm;
            }
        }
        m
    }

    /// Returns `LCP(rot(r1), rot(r2))` for `r1 < r2`.
    #[inline]
    fn lcp_rows(&self, r1: usize, r2: usize) -> u32 {
        debug_assert!(r1 < r2);
        self.min_inclusive(r1 + 1, r2)
    }
}

struct BwtModel {
    n: usize,
    orig_ptr: usize,
    r_orig: usize,
    open_admitted: bool,
    f_byte: Vec<u8>,
    fl: Vec<u32>,
    num_cycles: usize,
    is_primitive: bool,
    cycle_id: Vec<u32>,
    cycle_pos: Vec<u32>,
    cycle_len: Vec<u32>,
    cycle_start: Vec<usize>,
    cyc_text: Vec<u8>,
    rmq: BlockRmq,
}

impl BwtModel {
    fn from_column(l: &[u8], orig_ptr: usize) -> Self {
        let n = l.len();
        let mut counts = [0usize; 256];
        for &b in l {
            counts[b as usize] += 1;
        }
        let mut r_orig = usize::from(n > 0);
        for i in 1..n {
            if l[i] != l[i - 1] {
                r_orig += 1;
            }
        }
        let open_admitted = r_orig * 64 >= n && r_orig * 100 < 21 * n;
        Self::build(l, &counts, orig_ptr, r_orig, open_admitted)
    }

    fn from_raw(b: &RawBlock) -> Self {
        Self::build(&b.l, &b.counts, b.orig_ptr, b.r_orig, b.open_admitted)
    }

    fn build(
        l: &[u8],
        counts: &[usize; 256],
        orig_ptr: usize,
        r_orig: usize,
        open_admitted: bool,
    ) -> Self {
        let n = l.len();
        let mut starts = [0usize; 256];
        let mut acc = 0usize;
        let mut f_byte = vec![0u8; n];
        for c in 0..256 {
            starts[c] = acc;
            let e = acc + counts[c];
            f_byte[acc..e].fill(c as u8);
            acc = e;
        }
        let mut fl = vec![0u32; n];
        let mut pos = starts;
        for (y, &b) in l.iter().enumerate() {
            let x = pos[b as usize];
            fl[x] = y as u32;
            pos[b as usize] = x + 1;
        }

        // Cycle decomposition along FL
        let mut cycle_id = vec![u32::MAX; n];
        let mut cycle_pos = vec![0u32; n];
        let mut cycle_len = Vec::new();
        let mut cycle_start = Vec::new();
        let mut cyc_text = Vec::with_capacity(n);
        let mut cid = 0u32;
        for r0 in 0..n {
            if cycle_id[r0] != u32::MAX {
                continue;
            }
            let cstart = cyc_text.len();
            let mut r = r0;
            let mut p = 0u32;
            loop {
                cycle_id[r] = cid;
                cycle_pos[r] = p;
                cyc_text.push(f_byte[r]);
                r = fl[r] as usize;
                p += 1;
                if r == r0 {
                    break;
                }
            }
            cycle_start.push(cstart);
            cycle_len.push(p);
            cid += 1;
        }
        let num_cycles = cid as usize;

        // O(n) Kasai cyclic LCP (valid for primitive, non-primitive, and multi-cycle eBWT).
        let mut lcp = vec![0u32; n];
        let mut visited = vec![false; n];
        let mut has_copy_gap = false;
        for r0 in 0..n {
            if visited[r0] {
                continue;
            }
            let mut r = r0;
            let mut h = 0usize;
            loop {
                visited[r] = true;
                if r == 0 {
                    h = 0;
                } else {
                    let a = r - 1;
                    let b = r;
                    let ca = cycle_id[a] as usize;
                    let cb = cycle_id[b] as usize;
                    let sa = cycle_start[ca];
                    let sb = cycle_start[cb];
                    let la = cycle_len[ca] as usize;
                    let lb = cycle_len[cb] as usize;
                    let pa = cycle_pos[a] as usize;
                    let pb = cycle_pos[b] as usize;
                    let cap = n;
                    while h < cap {
                        let ba = cyc_text[sa + (pa + h) % la];
                        let bb = cyc_text[sb + (pb + h) % lb];
                        if ba != bb {
                            break;
                        }
                        h += 1;
                    }
                    lcp[r] = h as u32;
                    if h == cap {
                        has_copy_gap = true;
                    }
                    h = h.saturating_sub(1);
                }
                r = fl[r] as usize;
                if r == r0 {
                    break;
                }
            }
        }

        let is_primitive = num_cycles == 1 && !has_copy_gap;
        let rmq = BlockRmq::new(lcp);

        Self {
            n,
            orig_ptr,
            r_orig,
            open_admitted,
            f_byte,
            fl,
            num_cycles,
            is_primitive,
            cycle_id,
            cycle_pos,
            cycle_len,
            cycle_start,
            cyc_text,
            rmq,
        }
    }

    /// Returns the first `len` bytes of rotation `r`.
    fn context_bytes(&self, r: usize, len: usize) -> Vec<u8> {
        let cid = self.cycle_id[r] as usize;
        let cs = self.cycle_start[cid];
        let cl = self.cycle_len[cid] as usize;
        let cp = self.cycle_pos[r] as usize;
        let mut out = Vec::with_capacity(len);
        for d in 0..len {
            out.push(self.cyc_text[cs + (cp + d) % cl]);
        }
        out
    }

    /// Exact reproduction of `kgram-flat-frontier::find_top_kgram_interval`.
    fn find_top_kgram_interval(&self, k: usize) -> (usize, usize) {
        let n = self.n;
        if n == 0 {
            return (0, 0);
        }
        let mut best = (0usize, 0usize);
        let mut best_len = 0usize;
        let mut prev: Option<[u8; 4]> = None;
        let mut run_lo = 0usize;
        for x in 0..=n {
            let key = if x < n {
                let mut buf = [0u8; 4];
                let mut y = x;
                for slot in buf.iter_mut().take(k) {
                    *slot = self.f_byte[y];
                    y = self.fl[y] as usize;
                }
                Some(buf)
            } else {
                None
            };
            if key != prev {
                if prev.is_some() {
                    let len = x - run_lo;
                    if len > best_len {
                        best_len = len;
                        best = (run_lo, x);
                    }
                }
                run_lo = x;
                prev = key;
            }
        }
        best
    }
}

// ---------------------------------------------------------------------------
// Composition tree (all branching / right-special contexts via LCP intervals)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct TreeNode {
    lo: usize,
    hi: usize,
    depth: usize,
    parent: Option<usize>,
}

impl TreeNode {
    #[inline]
    fn k(&self) -> usize {
        self.hi - self.lo
    }
}

/// Enumerates all LCP-intervals `([lo, hi), depth)` with `depth >= 1` and `hi - lo >= 2`,
/// along with parent links in O(n) time.
fn build_composition_tree(lcp: &[u32]) -> Vec<TreeNode> {
    let n = lcp.len();
    if n < 2 {
        return Vec::new();
    }
    let mut nodes: Vec<TreeNode> = Vec::new();
    struct Frame {
        lo: usize,
        depth: usize,
        children: Vec<usize>,
    }
    let mut stack: Vec<Frame> = vec![Frame {
        lo: 0,
        depth: 0,
        children: Vec::new(),
    }];

    for i in 1..=n {
        let cur_lcp = if i < n { lcp[i] as usize } else { 0 };
        let mut last_lo = i - 1;
        let mut popped_child: Option<usize> = None;

        while let Some(top) = stack.last() {
            if top.depth <= cur_lcp {
                break;
            }
            let mut frame = stack.pop().unwrap();
            if let Some(ch) = popped_child.take() {
                frame.children.push(ch);
            }
            let hi = i;
            if frame.depth >= 1 && hi - frame.lo >= 2 {
                let id = nodes.len();
                for &ch in &frame.children {
                    nodes[ch].parent = Some(id);
                }
                nodes.push(TreeNode {
                    lo: frame.lo,
                    hi,
                    depth: frame.depth,
                    parent: None,
                });
                popped_child = Some(id);
            }
            last_lo = frame.lo;
        }

        let top_depth = stack.last().unwrap().depth;
        if cur_lcp > top_depth {
            let mut children = Vec::new();
            if let Some(ch) = popped_child.take() {
                children.push(ch);
            }
            stack.push(Frame {
                lo: last_lo,
                depth: cur_lcp,
                children,
            });
        } else {
            let top = stack.last_mut().unwrap();
            if let Some(ch) = popped_child.take() {
                top.children.push(ch);
            }
        }
    }

    nodes
}

// ---------------------------------------------------------------------------
// Exact evaluation of any context section A (single-context & general RMQ)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct SectionStats {
    k: usize,
    m: usize,
    sigma_d: usize,
    r_d: usize,
    spelling_b: usize,
    u1_b: usize,
    u1_vis: usize,
    one_b_vis: usize,
    covered_rows: usize,
    routing_b_flat: usize,
    routing_b_rle_u8: usize,
    routing_b_rle_1b: usize,
    dict_b_csr32: usize,
    total_b_flat: usize,
    total_b_rle_u8: usize,
    total_b_rle_1b: usize,
    wide_flat: bool,
    wide_rle: bool,
}

#[inline]
fn bits_needed(x: usize) -> u32 {
    let v = x.max(2) - 1;
    usize::BITS - v.leading_zeros()
}

#[allow(clippy::too_many_arguments)]
fn finalize_bytes(
    k: usize,
    m: usize,
    sigma_d: usize,
    r_d: usize,
    spelling_b: usize,
    u1_b: usize,
    u1_vis: usize,
    one_b_vis: usize,
    covered_rows: usize,
) -> SectionStats {
    let wide_flat = bits_needed(k) + bits_needed(sigma_d) > 32;
    let routing_b_flat = if wide_flat { 8 * k } else { 4 * k } + 8 * m;

    let wide_rle = k > u16::MAX as usize || sigma_d > u16::MAX as usize;
    let band_b = if wide_rle { 8 } else { 4 };
    let nblocks256 = k.div_ceil(256).max(1);
    let nwords64 = k.div_ceil(64).max(1);
    let routing_b_rle_u8 = k + 4 * nblocks256 + band_b * r_d + 48 + 8 * m;
    let routing_b_rle_1b = 8 * nwords64 + 4 * nblocks256 + band_b * r_d + 48 + 8 * m;

    let dict_b_csr32 = spelling_b + 4 * (sigma_d + 1) + 32;

    SectionStats {
        k,
        m,
        sigma_d,
        r_d,
        spelling_b,
        u1_b,
        u1_vis,
        one_b_vis,
        covered_rows,
        routing_b_flat,
        routing_b_rle_u8,
        routing_b_rle_1b,
        dict_b_csr32,
        total_b_flat: routing_b_flat + dict_b_csr32,
        total_b_rle_u8: routing_b_rle_u8 + dict_b_csr32,
        total_b_rle_1b: routing_b_rle_1b + dict_b_csr32,
        wide_flat,
        wide_rle,
    }
}

const FAST_LEN_CAP: usize = 512;

/// Reusable scratch buffers to avoid per-context heap allocations.
#[derive(Default)]
struct EvalScratch {
    /// `(cycle_id, cycle_pos, anchor_idx)`
    by_cyc: Vec<(u32, u32, u32)>,
    dest: Vec<u32>,
    lens: Vec<u32>,
    /// `(len, row, anchor_idx)` only for `len >= FAST_LEN_CAP`
    long_len: Vec<(u32, u32, u32)>,
    codes: Vec<u32>,
    anchors: Vec<u32>,
}

/// Fast O(k log k) exact evaluator for a SINGLE context interval `A = [lo, hi)` (m = 1, no extra orig_ptr).
/// Uses the Derived-BWT contiguity theorem: equal return words are contiguous in BWT order `[lo, hi)`,
/// so adjacent `len[a] == len[a-1] && lcp[lo + a] >= len[a]` is exact without sorting by length or RMQ.
fn eval_single_interval_fast(
    model: &BwtModel,
    lo: usize,
    hi: usize,
    sc: &mut EvalScratch,
) -> SectionStats {
    let k = hi - lo;
    debug_assert!(k >= 1);
    sc.by_cyc.clear();
    sc.by_cyc.reserve(k);
    for a in 0..k {
        let r = lo + a;
        sc.by_cyc
            .push((model.cycle_id[r], model.cycle_pos[r], a as u32));
    }
    sc.by_cyc.sort_unstable();

    sc.dest.resize(k, 0);
    sc.lens.resize(k, 0);
    let mut covered_rows = 0usize;
    let mut i = 0usize;
    while i < k {
        let cid = sc.by_cyc[i].0;
        let clen = model.cycle_len[cid as usize];
        let mut j = i + 1;
        while j < k && sc.by_cyc[j].0 == cid {
            j += 1;
        }
        let s = j - i;
        for t in 0..s {
            let cur = sc.by_cyc[i + t];
            let nxt = sc.by_cyc[i + (t + 1) % s];
            let a = cur.2 as usize;
            let len = if t + 1 < s {
                nxt.1 - cur.1
            } else {
                clen - cur.1 + nxt.1
            };
            sc.dest[a] = nxt.2;
            sc.lens[a] = len;
            covered_rows += len as usize;
        }
        i = j;
    }

    let lcp = &model.rmq.lcp;
    let mut sigma_d = 0usize;
    let mut r_d = 0usize;
    let mut spelling_b = 0usize;
    let mut u1_b = 0usize;
    let mut u1_vis = 0usize;
    let mut one_b_vis = 0usize;

    let mut cur_group_count = 0usize;
    let mut cur_group_len = 0usize;

    for a in 0..k {
        let len = sc.lens[a] as usize;
        if len == 1 {
            one_b_vis += 1;
        }
        let same_word = a > 0 && sc.lens[a] == sc.lens[a - 1] && lcp[lo + a] >= sc.lens[a];
        if same_word {
            cur_group_count += 1;
            if sc.dest[a] != sc.dest[a - 1] + 1 {
                r_d += 1;
            }
        } else {
            if a > 0 && cur_group_count == 1 {
                u1_b += cur_group_len;
                u1_vis += 1;
            }
            sigma_d += 1;
            r_d += 1;
            spelling_b += len;
            cur_group_count = 1;
            cur_group_len = len;
        }
    }
    if cur_group_count == 1 {
        u1_b += cur_group_len;
        u1_vis += 1;
    }

    finalize_bytes(
        k,
        1,
        sigma_d,
        r_d,
        spelling_b,
        u1_b,
        u1_vis,
        one_b_vis,
        covered_rows,
    )
}

/// Core O(k) single-pass deduplication given `anchors[0..k]` (strictly ascending BWT rows),
/// `dest[0..k]`, and `lens[0..k]`. For `len < FAST_LEN_CAP`, compares only against the most
/// recent row of that exact length (valid because BWT order is lexicographic).
fn dedup_and_score(
    model: &BwtModel,
    anchors: &[u32],
    m: usize,
    covered_rows: usize,
    sc: &mut EvalScratch,
) -> SectionStats {
    let k = anchors.len();
    sc.codes.resize(k, 0);
    sc.long_len.clear();

    let mut last_row = [u32::MAX; FAST_LEN_CAP];
    let mut last_code = [0u32; FAST_LEN_CAP];
    let mut last_cnt = [0u32; FAST_LEN_CAP];

    let mut next_code = 0u32;
    let mut sigma_d = 0usize;
    let mut spelling_b = 0usize;
    let mut u1_b = 0usize;
    let mut u1_vis = 0usize;
    let mut one_b_vis = 0usize;

    for a in 0..k {
        let len = sc.lens[a] as usize;
        let row = anchors[a];
        if len == 1 {
            one_b_vis += 1;
        }
        if len < FAST_LEN_CAP {
            let prev = last_row[len];
            if prev != u32::MAX && model.rmq.lcp_rows(prev as usize, row as usize) >= len as u32 {
                sc.codes[a] = last_code[len];
                if last_cnt[len] == 1 {
                    u1_b -= len;
                    u1_vis -= 1;
                }
                last_cnt[len] += 1;
            } else {
                let c = next_code;
                next_code += 1;
                sigma_d += 1;
                spelling_b += len;
                u1_b += len;
                u1_vis += 1;
                sc.codes[a] = c;
                last_code[len] = c;
                last_cnt[len] = 1;
            }
            last_row[len] = row;
        } else {
            sc.long_len.push((len as u32, row, a as u32));
        }
    }

    if !sc.long_len.is_empty() {
        sc.long_len.sort_unstable();
        let mut cur_code = 0u32;
        let mut cur_cnt = 0usize;
        let mut cur_len = 0usize;
        for idx in 0..sc.long_len.len() {
            let (len, row, a) = sc.long_len[idx];
            let same = if idx == 0 {
                false
            } else {
                let (plen, prow, _) = sc.long_len[idx - 1];
                plen == len && model.rmq.lcp_rows(prow as usize, row as usize) >= len
            };
            if same {
                cur_cnt += 1;
                sc.codes[a as usize] = cur_code;
            } else {
                if idx > 0 && cur_cnt == 1 {
                    u1_b += cur_len;
                    u1_vis += 1;
                }
                cur_code = next_code;
                next_code += 1;
                sigma_d += 1;
                spelling_b += len as usize;
                cur_cnt = 1;
                cur_len = len as usize;
                sc.codes[a as usize] = cur_code;
            }
        }
        if cur_cnt == 1 {
            u1_b += cur_len;
            u1_vis += 1;
        }
    }

    let mut r_d = 1usize;
    for a in 1..k {
        if sc.codes[a] != sc.codes[a - 1] || sc.dest[a] != sc.dest[a - 1] + 1 {
            r_d += 1;
        }
    }

    finalize_bytes(
        k,
        m,
        sigma_d,
        r_d,
        spelling_b,
        u1_b,
        u1_vis,
        one_b_vis,
        covered_rows,
    )
}

/// Exact general evaluator for ANY sorted list of distinct BWT rows `anchors`.
fn eval_anchors_rmq(
    model: &BwtModel,
    anchors: &[u32],
    m: usize,
    sc: &mut EvalScratch,
) -> SectionStats {
    let k = anchors.len();
    debug_assert!(k >= 1);
    sc.by_cyc.clear();
    sc.by_cyc.reserve(k);
    for (a, &r_u32) in anchors.iter().enumerate() {
        let r = r_u32 as usize;
        sc.by_cyc
            .push((model.cycle_id[r], model.cycle_pos[r], a as u32));
    }
    sc.by_cyc.sort_unstable();

    sc.dest.resize(k, 0);
    sc.lens.resize(k, 0);
    let mut covered_rows = 0usize;
    let mut i = 0usize;
    while i < k {
        let cid = sc.by_cyc[i].0;
        let clen = model.cycle_len[cid as usize];
        let mut j = i + 1;
        while j < k && sc.by_cyc[j].0 == cid {
            j += 1;
        }
        let s = j - i;
        for t in 0..s {
            let cur = sc.by_cyc[i + t];
            let nxt = sc.by_cyc[i + (t + 1) % s];
            let a = cur.2 as usize;
            let len = if t + 1 < s {
                nxt.1 - cur.1
            } else {
                clen - cur.1 + nxt.1
            };
            sc.dest[a] = nxt.2;
            sc.lens[a] = len;
            covered_rows += len as usize;
        }
        i = j;
    }

    dedup_and_score(model, anchors, m, covered_rows, sc)
}

fn eval_intervals_rmq(
    model: &BwtModel,
    intervals: &[(usize, usize)],
    include_orig_ptr: bool,
    sc: &mut EvalScratch,
) -> SectionStats {
    sc.anchors.clear();
    let total_k: usize = intervals.iter().map(|&(lo, hi)| hi - lo).sum();
    sc.anchors.reserve(total_k + usize::from(include_orig_ptr));
    for &(lo, hi) in intervals {
        for r in lo..hi {
            sc.anchors.push(r as u32);
        }
    }
    if include_orig_ptr {
        sc.anchors.push(model.orig_ptr as u32);
    }
    sc.anchors.sort_unstable();
    sc.anchors.dedup();
    let anchors = std::mem::take(&mut sc.anchors);
    let stats = eval_anchors_rmq(model, &anchors, intervals.len(), sc);
    sc.anchors = anchors;
    stats
}

// ---------------------------------------------------------------------------
// Direct brute-force FL walk oracle for E0 exactness verification
// ---------------------------------------------------------------------------

fn oracle_walk_section(model: &BwtModel, anchors: &[u32], m: usize) -> SectionStats {
    let n = model.n;
    let k = anchors.len();
    let mut row_to_a = vec![u32::MAX; n];
    for (a, &r) in anchors.iter().enumerate() {
        row_to_a[r as usize] = a as u32;
    }
    let mut dest = vec![0u32; k];
    let mut words: Vec<Vec<u8>> = Vec::with_capacity(k);
    let mut word_id: HashMap<Vec<u8>, u32> = HashMap::new();
    let mut word_counts: Vec<usize> = Vec::new();
    let mut word_lens: Vec<usize> = Vec::new();
    let mut codes = vec![0u32; k];
    let mut covered = 0usize;
    let mut one_b_vis = 0usize;

    for (a, &r0_u32) in anchors.iter().enumerate() {
        let mut r = r0_u32 as usize;
        let mut w = Vec::new();
        loop {
            w.push(model.f_byte[r]);
            r = model.fl[r] as usize;
            if row_to_a[r] != u32::MAX {
                dest[a] = row_to_a[r];
                break;
            }
        }
        covered += w.len();
        if w.len() == 1 {
            one_b_vis += 1;
        }
        let id = if let Some(&existing) = word_id.get(&w) {
            word_counts[existing as usize] += 1;
            existing
        } else {
            let new_id = word_counts.len() as u32;
            word_lens.push(w.len());
            word_counts.push(1);
            word_id.insert(w.clone(), new_id);
            new_id
        };
        codes[a] = id;
        words.push(w);
    }

    let sigma_d = word_counts.len();
    let spelling_b: usize = word_lens.iter().sum();
    let mut u1_b = 0usize;
    let mut u1_vis = 0usize;
    for (i, &c) in word_counts.iter().enumerate() {
        if c == 1 {
            u1_b += word_lens[i];
            u1_vis += 1;
        }
    }
    let mut r_d = 1usize;
    for a in 1..k {
        if codes[a] != codes[a - 1] || dest[a] != dest[a - 1] + 1 {
            r_d += 1;
        }
    }

    finalize_bytes(
        k, m, sigma_d, r_d, spelling_b, u1_b, u1_vis, one_b_vis, covered,
    )
}

fn naive_bwt_from_text(text: &[u8]) -> (Vec<u8>, usize) {
    let n = text.len();
    let mut rots: Vec<usize> = (0..n).collect();
    rots.sort_by(|&a, &b| {
        for d in 0..n {
            let ca = text[(a + d) % n];
            let cb = text[(b + d) % n];
            if ca != cb {
                return ca.cmp(&cb);
            }
        }
        a.cmp(&b)
    });
    let mut l = Vec::with_capacity(n);
    let mut orig_ptr = 0usize;
    for (i, &p) in rots.iter().enumerate() {
        if p == 0 {
            orig_ptr = i;
        }
        l.push(text[(p + n - 1) % n]);
    }
    (l, orig_ptr)
}

struct XorShift64(u64);
impl XorShift64 {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn gen_range(&mut self, bound: usize) -> usize {
        (self.next() as usize) % bound
    }
}

fn run_selftest() {
    let mut rng = XorShift64(0x9e37_79b9_7f4a_7c15);
    let mut single_cases = 0usize;
    let mut multi_cases = 0usize;
    let mut lcp_checks = 0usize;
    let mut sc = EvalScratch::default();

    let mut test_columns: Vec<(String, Vec<u8>, usize)> = Vec::new();
    // 1. Random primitive & periodic texts over alphabet sizes 2, 3, 4
    for trial in 0..120 {
        let alpha = [2usize, 3, 4][trial % 3];
        let n = 10 + rng.gen_range(90);
        let mut text = vec![0u8; n];
        for b in &mut text {
            *b = b'a' + rng.gen_range(alpha) as u8;
        }
        let (l, orig) = naive_bwt_from_text(&text);
        test_columns.push((format!("rand_a{alpha}_n{n}_{trial}"), l, orig));
    }
    // 2. Explicit periodic texts u^q (q = 2, 3, 4)
    for (pat, q) in [
        (&b"ab"[..], 5),
        (&b"aab"[..], 4),
        (&b"abac"[..], 3),
        (&b"abcba"[..], 3),
        (&b"aaa"[..], 4),
    ] {
        let mut text = Vec::new();
        for _ in 0..q {
            text.extend_from_slice(pat);
        }
        let (l, orig) = naive_bwt_from_text(&text);
        test_columns.push((format!("periodic_{}_{q}", pat.len()), l, orig));
    }
    // 3. Arbitrary multi-cycle BWT columns L directly (extended BWT)
    for trial in 0..60 {
        let alpha = [2usize, 3, 4][trial % 3];
        let n = 12 + rng.gen_range(50);
        let mut l = vec![0u8; n];
        for b in &mut l {
            *b = b'a' + rng.gen_range(alpha) as u8;
        }
        test_columns.push((format!("ebwt_a{alpha}_n{n}_{trial}"), l, 0));
    }

    for (label, l, orig_ptr) in &test_columns {
        let model = BwtModel::from_column(l, *orig_ptr);
        // Verify Kasai cyclic LCP directly against brute-force rotation comparison
        for r in 1..model.n {
            let ca = model.cycle_id[r - 1] as usize;
            let cb = model.cycle_id[r] as usize;
            let sa = model.cycle_start[ca];
            let sb = model.cycle_start[cb];
            let la = model.cycle_len[ca] as usize;
            let lb = model.cycle_len[cb] as usize;
            let pa = model.cycle_pos[r - 1] as usize;
            let pb = model.cycle_pos[r] as usize;
            let mut want = 0u32;
            while (want as usize) < model.n {
                if model.cyc_text[sa + (pa + want as usize) % la]
                    != model.cyc_text[sb + (pb + want as usize) % lb]
                {
                    break;
                }
                want += 1;
            }
            assert_eq!(
                model.rmq.lcp[r], want,
                "{label}: LCP mismatch at row {r}: got {}, want {want}",
                model.rmq.lcp[r]
            );
            lcp_checks += 1;
        }

        // Verify every branching context in the composition tree:
        // fast single-interval == general RMQ == brute-force FL oracle!
        let nodes = build_composition_tree(&model.rmq.lcp);
        for nd in &nodes {
            let fast = eval_single_interval_fast(&model, nd.lo, nd.hi, &mut sc);
            let anchors: Vec<u32> = (nd.lo as u32..nd.hi as u32).collect();
            let rmq_s = eval_anchors_rmq(&model, &anchors, 1, &mut sc);
            let orc = oracle_walk_section(&model, &anchors, 1);
            assert_eq!(
                fast, orc,
                "{label}: single-context fast != oracle on [{}, {}) d={}",
                nd.lo, nd.hi, nd.depth
            );
            assert_eq!(
                rmq_s, orc,
                "{label}: single-context rmq != oracle on [{}, {}) d={}",
                nd.lo, nd.hi, nd.depth
            );
            single_cases += 1;
        }

        // Verify random prefix-free antichains (m = 1..8), both with and without orig_ptr
        if !nodes.is_empty() {
            for _ in 0..15 {
                let target_m = 1 + rng.gen_range(8);
                let mut chosen: Vec<(usize, usize)> = Vec::new();
                for _ in 0..target_m * 4 {
                    if chosen.len() >= target_m {
                        break;
                    }
                    let nd = &nodes[rng.gen_range(nodes.len())];
                    if chosen.iter().all(|&(a, b)| nd.hi <= a || b <= nd.lo) {
                        chosen.push((nd.lo, nd.hi));
                    }
                }
                if chosen.is_empty() {
                    continue;
                }
                chosen.sort_unstable();
                for include_orig in [false, true] {
                    let rmq_s = eval_intervals_rmq(&model, &chosen, include_orig, &mut sc);
                    let mut anchors = Vec::new();
                    for &(lo, hi) in &chosen {
                        for r in lo..hi {
                            anchors.push(r as u32);
                        }
                    }
                    if include_orig {
                        anchors.push(model.orig_ptr as u32);
                    }
                    anchors.sort_unstable();
                    anchors.dedup();
                    let orc = oracle_walk_section(&model, &anchors, chosen.len());
                    assert_eq!(
                        rmq_s,
                        orc,
                        "{label}: multi-context rmq != oracle (m={}, orig={include_orig})",
                        chosen.len()
                    );
                    if !include_orig && model.num_cycles == 1 && chosen.len() >= 2 {
                        // Insert intervals in arbitrary (non-sorted) order to hammer left/mid/right seams
                        let mut perm = chosen.clone();
                        for idx in (1..perm.len()).rev() {
                            let j = rng.gen_range(idx + 1);
                            perm.swap(idx, j);
                        }
                        let mut inc = IncrementalGreedy::new(&model);
                        let mut partial: Vec<(usize, usize)> = Vec::new();
                        for &(clo, chi) in &perm {
                            let mut cand_cyc = Vec::with_capacity(chi - clo);
                            for r in clo..chi {
                                cand_cyc.push((model.cycle_pos[r], r as u32));
                            }
                            cand_cyc.sort_unstable();
                            let ins = inc.cur_intervals.partition_point(|&(lo, _)| lo < clo);
                            if !partial.is_empty() {
                                let ins_off = if ins < inc.cur_offs.len() {
                                    inc.cur_offs[ins]
                                } else {
                                    inc.cur_cyc.len()
                                };
                                let got = inc.eval_add(clo, &cand_cyc, ins_off);
                                let mut test_ivs = partial.clone();
                                test_ivs.push((clo, chi));
                                test_ivs.sort_unstable();
                                let mut anc = Vec::new();
                                for &(a, b) in &test_ivs {
                                    for r in a..b {
                                        anc.push(r as u32);
                                    }
                                }
                                let want = oracle_walk_section(&model, &anc, test_ivs.len());
                                assert_eq!(
                                    got,
                                    want,
                                    "{label}: IncrementalGreedy::eval_add != oracle (m={})",
                                    test_ivs.len()
                                );
                            }
                            inc.commit_add(clo, chi, &cand_cyc, ins);
                            partial.push((clo, chi));
                        }
                    }
                    multi_cases += 1;
                }
            }
        }
    }

    println!(
        "E0 SELFTEST PASS: {} columns, {} LCP rows, {} single-context nodes, {} multi-context antichains, 0 mismatches",
        test_columns.len(),
        lcp_checks,
        single_cases,
        multi_cases
    );
}

// ---------------------------------------------------------------------------
// Helpers for context formatting and whitespace detection
// ---------------------------------------------------------------------------

fn format_ctx_preview(bytes: &[u8]) -> String {
    let mut s = String::new();
    for &b in bytes.iter().take(24) {
        match b {
            b'\n' => s.push_str("\\n"),
            b'\r' => s.push_str("\\r"),
            b'\t' => s.push_str("\\t"),
            b'\\' => s.push_str("\\\\"),
            0x20..=0x7e => s.push(b as char),
            _ => s.push_str(&format!("\\x{b:02x}")),
        }
    }
    if bytes.len() > 24 {
        s.push_str("...");
    }
    s
}

fn is_all_whitespace(bytes: &[u8]) -> bool {
    bytes.iter().all(|b| b.is_ascii_whitespace())
}

// ---------------------------------------------------------------------------
// Q1 & Q2 per-block analysis
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct ContextHit {
    depth: usize,
    preview: String,
    stats: SectionStats,
}

#[derive(Clone, Debug)]
struct BucketBest {
    count: usize,
    min_u1_n: f64,
    min_tot_u8_n: f64,
    min_spell_n: f64,
    sum_rd_k: f64,
    sum_sd_k: f64,
}

impl Default for BucketBest {
    fn default() -> Self {
        Self {
            count: 0,
            min_u1_n: f64::INFINITY,
            min_tot_u8_n: f64::INFINITY,
            min_spell_n: f64::INFINITY,
            sum_rd_k: 0.0,
            sum_sd_k: 0.0,
        }
    }
}

impl BucketBest {
    fn observe(&mut self, n: usize, s: &SectionStats) {
        self.count += 1;
        let nf = n as f64;
        let u1 = s.u1_b as f64 / nf;
        let tot = s.total_b_rle_u8 as f64 / nf;
        let sp = s.spelling_b as f64 / nf;
        if u1 < self.min_u1_n {
            self.min_u1_n = u1;
        }
        if tot < self.min_tot_u8_n {
            self.min_tot_u8_n = tot;
        }
        if sp < self.min_spell_n {
            self.min_spell_n = sp;
        }
        self.sum_rd_k += s.r_d as f64 / s.k as f64;
        self.sum_sd_k += s.sigma_d as f64 / s.k as f64;
    }

    fn merge(&mut self, o: &BucketBest) {
        if o.count == 0 {
            return;
        }
        self.count += o.count;
        self.min_u1_n = self.min_u1_n.min(o.min_u1_n);
        self.min_tot_u8_n = self.min_tot_u8_n.min(o.min_tot_u8_n);
        self.min_spell_n = self.min_spell_n.min(o.min_spell_n);
        self.sum_rd_k += o.sum_rd_k;
        self.sum_sd_k += o.sum_sd_k;
    }
}

const DEPTH_BUCKET_NAMES: &[&str] = &["d=1", "d=2", "d=3", "d=4", "d=5..8", "d=9..16", "d>16"];
fn depth_bucket(d: usize) -> usize {
    match d {
        1 => 0,
        2 => 1,
        3 => 2,
        4 => 3,
        5..=8 => 4,
        9..=16 => 5,
        _ => 6,
    }
}

const FREQ_BUCKET_NAMES: &[&str] = &["<0.5%", "0.5..1%", "1..2%", "2..5%", "5..10%", ">=10%"];
fn freq_bucket(k: usize, n: usize) -> usize {
    let pct = 100.0 * (k as f64) / (n as f64);
    if pct < 0.5 {
        0
    } else if pct < 1.0 {
        1
    } else if pct < 2.0 {
        2
    } else if pct < 5.0 {
        3
    } else if pct < 10.0 {
        4
    } else {
        5
    }
}

struct MultiResult {
    selector: &'static str,
    m_target: usize,
    stats: SectionStats,
}

struct BlockReport {
    corpus: &'static str,
    block_idx: usize,
    n: usize,
    r_orig: usize,
    open_admitted: bool,
    num_cycles: usize,
    is_primitive: bool,
    total_tree_nodes: usize,
    eval_k64_nodes: usize,
    eval_rare_nodes: usize,
    // E1 exact baselines
    top_kgram_no_orig: [SectionStats; 4],
    top_kgram_with_orig: [SectionStats; 4],
    // Q1 single-context composition tree optima
    best_tot_u8: ContextHit,
    best_tot_flat: ContextHit,
    best_u1: ContextHit,
    best_spell: ContextHit,
    best_joint_gate: Option<ContextHit>,
    // Q1 best single context restricted to |w| >= 2
    best_d2_tot_u8: Option<ContextHit>,
    best_d2_u1: Option<ContextHit>,
    // Q1 buckets
    depth_buckets: [BucketBest; 7],
    freq_buckets: [BucketBest; 6],
    // Q1 chain descent from top_1gram (depth 1 -> child -> ... up to 6 steps)
    chain_steps: Vec<ContextHit>,
    // Q2 multi-context cuts
    multi: Vec<MultiResult>,
}

fn select_disjoint_top(
    candidates: &[usize],
    nodes: &[TreeNode],
    max_m: usize,
) -> Vec<(usize, usize)> {
    let mut chosen: Vec<(usize, usize)> = Vec::new();
    for &idx in candidates {
        if chosen.len() >= max_m {
            break;
        }
        let nd = &nodes[idx];
        if chosen.iter().all(|&(a, b)| nd.hi <= a || b <= nd.lo) {
            chosen.push((nd.lo, nd.hi));
        }
    }
    chosen
}

/// Exact O(cand_k) incremental greedy state for single-cycle blocks.
struct IncrementalGreedy<'a> {
    text2: Vec<u8>,
    clen: u32,
    cur_intervals: Vec<(usize, usize)>,
    cur_offs: Vec<usize>,
    /// Sorted by `cycle_pos`: `(pos, row, old_rank)`
    cur_cyc: Vec<(u32, u32, u32)>,
    cur_dest: Vec<u32>,
    cur_lens: Vec<u32>,
    cur_code: Vec<u32>,
    /// `cur_lf[dest_a] = src_a`
    cur_lf: Vec<u32>,
    word_start: Vec<u32>,
    word_len: Vec<u32>,
    word_cnt: Vec<u32>,
    hash_buckets: HashMap<u64, Vec<u32>>,
    sigma_d: usize,
    r_d: usize,
    spelling_b: usize,
    u1_b: usize,
    u1_vis: usize,
    one_b_vis: usize,
    _marker: std::marker::PhantomData<&'a BwtModel>,
}

#[inline]
fn hash_slice(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

impl<'a> IncrementalGreedy<'a> {
    fn new(model: &'a BwtModel) -> Self {
        debug_assert_eq!(model.num_cycles, 1);
        let clen = model.cycle_len[0];
        let mut text2 = Vec::with_capacity(clen as usize * 2);
        text2.extend_from_slice(&model.cyc_text);
        text2.extend_from_slice(&model.cyc_text);
        Self {
            text2,
            clen,
            cur_intervals: Vec::new(),
            cur_offs: Vec::new(),
            cur_cyc: Vec::new(),
            cur_dest: Vec::new(),
            cur_lens: Vec::new(),
            cur_code: Vec::new(),
            cur_lf: Vec::new(),
            word_start: Vec::new(),
            word_len: Vec::new(),
            word_cnt: Vec::new(),
            hash_buckets: HashMap::new(),
            sigma_d: 0,
            r_d: 0,
            spelling_b: 0,
            u1_b: 0,
            u1_vis: 0,
            one_b_vis: 0,
            _marker: std::marker::PhantomData,
        }
    }

    #[inline]
    fn word_slice(&self, start: u32, len: u32) -> &[u8] {
        let s = start as usize;
        &self.text2[s..s + len as usize]
    }

    fn lookup_existing(&self, start: u32, len: u32, h: u64) -> Option<u32> {
        let slice = self.word_slice(start, len);
        if let Some(bucket) = self.hash_buckets.get(&h) {
            for &wid in bucket {
                if self.word_len[wid as usize] == len
                    && self.word_slice(self.word_start[wid as usize], len) == slice
                {
                    return Some(wid);
                }
            }
        }
        None
    }

    fn eval_add(&self, clo: usize, cand_cyc: &[(u32, u32)], ins_off: usize) -> SectionStats {
        let cur_k = self.cur_cyc.len();
        let cand_k = cand_cyc.len();
        let new_m = self.cur_intervals.len() + 1;
        let k_new = cur_k + cand_k;
        debug_assert!(cur_k > 0 && cand_k > 0);

        let ins_off_u32 = ins_off as u32;
        let cand_k_u32 = cand_k as u32;
        let clo_u32 = clo as u32;

        let map_old = |oa: u32| -> u32 {
            if oa < ins_off_u32 {
                oa
            } else {
                oa + cand_k_u32
            }
        };

        let mut gap_groups: Vec<(usize, usize, usize)> = Vec::with_capacity(cand_k);
        let mut cursor = 0usize;
        let mut ci = 0usize;
        while ci < cand_k {
            let p = cand_cyc[ci].0;
            let nxt = if p < self.cur_cyc[0].0 {
                0
            } else if p > self.cur_cyc[cur_k - 1].0 {
                cur_k
            } else {
                let mut step = 1usize;
                let mut hi = cursor;
                while hi < cur_k && self.cur_cyc[hi].0 < p {
                    cursor = hi;
                    hi = (hi + step).min(cur_k);
                    step <<= 1;
                }
                let lo = cursor;
                let off = self.cur_cyc[lo..hi].partition_point(|&(cp, _, _)| cp < p);
                cursor = lo + off;
                cursor
            };
            let g = if nxt == 0 { cur_k - 1 } else { nxt - 1 };
            let upper_p = if nxt < cur_k {
                Some(self.cur_cyc[nxt].0)
            } else {
                None
            };
            let start_ci = ci;
            ci += 1;
            if let Some(up) = upper_p {
                while ci < cand_k && cand_cyc[ci].0 < up {
                    ci += 1;
                }
            } else {
                ci = cand_k;
            }
            gap_groups.push((g, start_ci, ci));
        }
        let wrap_merged = gap_groups.len() >= 2
            && gap_groups[0].0 == cur_k - 1
            && gap_groups[gap_groups.len() - 1].0 == cur_k - 1;

        struct DeltaAcc<'b> {
            owner: &'b IncrementalGreedy<'b>,
            sigma_d: isize,
            spelling_b: isize,
            u1_b: isize,
            u1_vis: isize,
            one_b_vis: isize,
            existing_delta: HashMap<u32, i32>,
            temp_words: Vec<(u32, u32, u32)>,
            temp_buckets: HashMap<u64, Vec<u32>>,
            base_new_code: u32,
            mod_old: HashMap<u32, (u32, u32)>,
            cand_cd: Vec<(u32, u32)>,
        }
        impl<'b> DeltaAcc<'b> {
            fn dec_existing(&mut self, wid: u32, len: usize) {
                let old_base = self.owner.word_cnt[wid as usize] as i32;
                let entry = self.existing_delta.entry(wid).or_insert(0);
                let before = old_base + *entry;
                *entry -= 1;
                if before == 2 {
                    self.u1_b += len as isize;
                    self.u1_vis += 1;
                } else if before == 1 {
                    self.u1_b -= len as isize;
                    self.u1_vis -= 1;
                    self.spelling_b -= len as isize;
                    self.sigma_d -= 1;
                }
            }

            fn add_piece(&mut self, start: u32, len: u32) -> u32 {
                let len_us = len as usize;
                if len_us == 1 {
                    self.one_b_vis += 1;
                }
                let slice = self.owner.word_slice(start, len);
                let h = hash_slice(slice);
                if let Some(wid) = self.owner.lookup_existing(start, len, h) {
                    let old_base = self.owner.word_cnt[wid as usize] as i32;
                    let entry = self.existing_delta.entry(wid).or_insert(0);
                    let before = old_base + *entry;
                    *entry += 1;
                    if before == 0 {
                        self.sigma_d += 1;
                        self.spelling_b += len_us as isize;
                        self.u1_b += len_us as isize;
                        self.u1_vis += 1;
                    } else if before == 1 {
                        self.u1_b -= len_us as isize;
                        self.u1_vis -= 1;
                    }
                    return wid;
                }
                if let Some(tb) = self.temp_buckets.get(&h) {
                    for &tid in tb {
                        let (ts, tl, tcnt) = self.temp_words[tid as usize];
                        if tl == len && self.owner.word_slice(ts, tl) == slice {
                            if tcnt == 1 {
                                self.u1_b -= len_us as isize;
                                self.u1_vis -= 1;
                            }
                            self.temp_words[tid as usize].2 = tcnt + 1;
                            return self.base_new_code + tid;
                        }
                    }
                }
                let tid = self.temp_words.len() as u32;
                self.temp_words.push((start, len, 1));
                self.temp_buckets.entry(h).or_default().push(tid);
                self.sigma_d += 1;
                self.spelling_b += len_us as isize;
                self.u1_b += len_us as isize;
                self.u1_vis += 1;
                self.base_new_code + tid
            }

            fn process_group(
                &mut self,
                g: usize,
                pts: &[(u32, u32)],
                ins_off_u32: u32,
                cand_k_u32: u32,
                clo_u32: u32,
            ) {
                let cur_k = self.owner.cur_cyc.len();
                let clen = self.owner.clen;
                let (g_pos, _, g_old_a) = self.owner.cur_cyc[g];
                let g_next = (g + 1) % cur_k;
                let (gn_pos, _, gn_old_a) = self.owner.cur_cyc[g_next];

                let old_len = self.owner.cur_lens[g_old_a as usize] as usize;
                let old_wid = self.owner.cur_code[g_old_a as usize];
                if old_len == 1 {
                    self.one_b_vis -= 1;
                }
                self.dec_existing(old_wid, old_len);

                let (p0, r0) = pts[0];
                let len0 = if p0 > g_pos {
                    p0 - g_pos
                } else {
                    clen - g_pos + p0
                };
                let code0 = self.add_piece(g_pos, len0);
                let dest0 = ins_off_u32 + (r0 - clo_u32);
                self.mod_old.insert(g_old_a, (code0, dest0));

                for t in 0..pts.len() - 1 {
                    let (pa, ra) = pts[t];
                    let (pb, rb) = pts[t + 1];
                    let len = if pb > pa { pb - pa } else { clen - pa + pb };
                    let c = self.add_piece(pa, len);
                    let d = ins_off_u32 + (rb - clo_u32);
                    self.cand_cd[(ra - clo_u32) as usize] = (c, d);
                }

                let (pl, rl) = pts[pts.len() - 1];
                let len_last = if gn_pos > pl {
                    gn_pos - pl
                } else {
                    clen - pl + gn_pos
                };
                let c_last = self.add_piece(pl, len_last);
                let d_last = if gn_old_a < ins_off_u32 {
                    gn_old_a
                } else {
                    gn_old_a + cand_k_u32
                };
                self.cand_cd[(rl - clo_u32) as usize] = (c_last, d_last);
            }
        }

        let mut acc = DeltaAcc {
            owner: self,
            sigma_d: self.sigma_d as isize,
            spelling_b: self.spelling_b as isize,
            u1_b: self.u1_b as isize,
            u1_vis: self.u1_vis as isize,
            one_b_vis: self.one_b_vis as isize,
            existing_delta: HashMap::with_capacity(cand_k * 2),
            temp_words: Vec::new(),
            temp_buckets: HashMap::new(),
            base_new_code: self.word_start.len() as u32,
            mod_old: HashMap::with_capacity(gap_groups.len() * 2),
            cand_cd: vec![(0, 0); cand_k],
        };

        if wrap_merged {
            let last_idx = gap_groups.len() - 1;
            for &(g, s, e) in &gap_groups[1..last_idx] {
                acc.process_group(g, &cand_cyc[s..e], ins_off_u32, cand_k_u32, clo_u32);
            }
            let (_, s_hi, e_hi) = gap_groups[last_idx];
            let (_, s_lo, e_lo) = gap_groups[0];
            let mut combined = Vec::with_capacity((e_hi - s_hi) + (e_lo - s_lo));
            combined.extend_from_slice(&cand_cyc[s_hi..e_hi]);
            combined.extend_from_slice(&cand_cyc[s_lo..e_lo]);
            acc.process_group(cur_k - 1, &combined, ins_off_u32, cand_k_u32, clo_u32);
        } else {
            for &(g, s, e) in &gap_groups {
                acc.process_group(g, &cand_cyc[s..e], ins_off_u32, cand_k_u32, clo_u32);
            }
        }

        let DeltaAcc {
            sigma_d,
            spelling_b,
            u1_b,
            u1_vis,
            one_b_vis,
            mod_old,
            cand_cd,
            ..
        } = acc;

        let mut r_d = self.r_d as isize;
        let old_bnd = |a: usize| -> isize {
            isize::from(
                self.cur_code[a] != self.cur_code[a - 1]
                    || self.cur_dest[a] != self.cur_dest[a - 1] + 1,
            )
        };
        let new_old_cd = |oa: usize| -> (u32, u32) {
            if let Some(&cd) = mod_old.get(&(oa as u32)) {
                cd
            } else {
                (self.cur_code[oa], map_old(self.cur_dest[oa]))
            }
        };

        let mut touched_old_pairs: Vec<usize> = Vec::with_capacity(mod_old.len() * 2 + 2);
        for &oa_u32 in mod_old.keys() {
            let oa = oa_u32 as usize;
            if oa > 0 && oa != ins_off {
                touched_old_pairs.push(oa);
            }
            if oa + 1 < cur_k && oa + 1 != ins_off {
                touched_old_pairs.push(oa + 1);
            }
        }
        if ins_off > 0 && ins_off < cur_k {
            let src_of_ins = self.cur_lf[ins_off] as usize;
            if src_of_ins > 0 && src_of_ins != ins_off {
                touched_old_pairs.push(src_of_ins);
            }
        }
        touched_old_pairs.sort_unstable();
        touched_old_pairs.dedup();
        for a in touched_old_pairs {
            r_d -= old_bnd(a);
            let (c0, d0) = new_old_cd(a - 1);
            let (c1, d1) = new_old_cd(a);
            r_d += isize::from(c1 != c0 || d1 != d0 + 1);
        }

        if ins_off > 0 && ins_off < cur_k {
            r_d -= old_bnd(ins_off);
        }
        if ins_off > 0 {
            let (c0, d0) = new_old_cd(ins_off - 1);
            let (c1, d1) = cand_cd[0];
            r_d += isize::from(c1 != c0 || d1 != d0 + 1);
        }
        for t in 1..cand_k {
            let (c0, d0) = cand_cd[t - 1];
            let (c1, d1) = cand_cd[t];
            r_d += isize::from(c1 != c0 || d1 != d0 + 1);
        }
        if ins_off < cur_k {
            let (c0, d0) = cand_cd[cand_k - 1];
            let (c1, d1) = new_old_cd(ins_off);
            r_d += isize::from(c1 != c0 || d1 != d0 + 1);
        }

        finalize_bytes(
            k_new,
            new_m,
            sigma_d as usize,
            r_d as usize,
            spelling_b as usize,
            u1_b as usize,
            u1_vis as usize,
            one_b_vis as usize,
            self.clen as usize,
        )
    }

    fn commit_add(&mut self, clo: usize, chi: usize, cand_cyc: &[(u32, u32)], ins: usize) {
        let cand_k = chi - clo;
        let ins_off = if ins < self.cur_offs.len() {
            self.cur_offs[ins]
        } else {
            self.cur_cyc.len()
        };
        let ins_off_u32 = ins_off as u32;
        let cand_k_u32 = cand_k as u32;
        let clo_u32 = clo as u32;

        let mut next_cyc = Vec::with_capacity(self.cur_cyc.len() + cand_k);
        let mut i = 0usize;
        let mut j = 0usize;
        while i < self.cur_cyc.len() || j < cand_cyc.len() {
            let take_cur = if j >= cand_cyc.len() {
                true
            } else if i >= self.cur_cyc.len() {
                false
            } else {
                self.cur_cyc[i].0 < cand_cyc[j].0
            };
            if take_cur {
                let (p, r, oa) = self.cur_cyc[i];
                i += 1;
                let na = if oa < ins_off_u32 {
                    oa
                } else {
                    oa + cand_k_u32
                };
                next_cyc.push((p, r, na));
            } else {
                let (p, r) = cand_cyc[j];
                j += 1;
                next_cyc.push((p, r, ins_off_u32 + (r - clo_u32)));
            }
        }
        self.cur_cyc = next_cyc;
        self.cur_intervals.insert(ins, (clo, chi));
        self.cur_offs.clear();
        let mut acc = 0usize;
        for &(lo, hi) in &self.cur_intervals {
            self.cur_offs.push(acc);
            acc += hi - lo;
        }

        let k = self.cur_cyc.len();
        self.cur_dest.resize(k, 0);
        self.cur_lens.resize(k, 0);
        self.cur_code.resize(k, 0);
        self.cur_lf.resize(k, 0);
        self.word_start.clear();
        self.word_len.clear();
        self.word_cnt.clear();
        self.hash_buckets.clear();
        self.sigma_d = 0;
        self.spelling_b = 0;
        self.u1_b = 0;
        self.u1_vis = 0;
        self.one_b_vis = 0;

        for t in 0..k {
            let (p0, _, a0) = self.cur_cyc[t];
            let (p1, _, a1) = self.cur_cyc[(t + 1) % k];
            let len = if t + 1 < k {
                p1 - p0
            } else {
                self.clen - p0 + p1
            };
            self.cur_dest[a0 as usize] = a1;
            self.cur_lf[a1 as usize] = a0;
            self.cur_lens[a0 as usize] = len;
            if len == 1 {
                self.one_b_vis += 1;
            }
            let h = hash_slice(self.word_slice(p0, len));
            let wid = if let Some(existing) = self.lookup_existing(p0, len, h) {
                let old_c = self.word_cnt[existing as usize];
                self.word_cnt[existing as usize] = old_c + 1;
                if old_c == 1 {
                    self.u1_b -= len as usize;
                    self.u1_vis -= 1;
                }
                existing
            } else {
                let new_id = self.word_start.len() as u32;
                self.word_start.push(p0);
                self.word_len.push(len);
                self.word_cnt.push(1);
                self.hash_buckets.entry(h).or_default().push(new_id);
                self.sigma_d += 1;
                self.spelling_b += len as usize;
                self.u1_b += len as usize;
                self.u1_vis += 1;
                new_id
            };
            self.cur_code[a0 as usize] = wid;
        }
        let mut r_d = 1usize;
        for a in 1..k {
            if self.cur_code[a] != self.cur_code[a - 1]
                || self.cur_dest[a] != self.cur_dest[a - 1] + 1
            {
                r_d += 1;
            }
        }
        self.r_d = r_d;
    }
}

fn run_greedy_cut(
    model: &BwtModel,
    pool_nodes: &[usize],
    nodes: &[TreeNode],
    max_m: usize,
    minimize_u1: bool,
    sc: &mut EvalScratch,
) -> Vec<(usize, SectionStats)> {
    if model.num_cycles != 1 {
        let mut chosen: Vec<(usize, usize)> = Vec::new();
        let mut snapshots = Vec::new();
        let mut cur_best: Option<SectionStats> = None;
        for step in 1..=max_m {
            let mut best_cand: Option<((usize, usize), SectionStats)> = None;
            for &idx in pool_nodes {
                let nd = &nodes[idx];
                if !chosen.iter().all(|&(a, b)| nd.hi <= a || b <= nd.lo) {
                    continue;
                }
                chosen.push((nd.lo, nd.hi));
                let s = eval_intervals_rmq(model, &chosen, false, sc);
                chosen.pop();
                let better = match &best_cand {
                    None => true,
                    Some((_, bs)) => {
                        if minimize_u1 {
                            (s.u1_b, s.total_b_rle_u8) < (bs.u1_b, bs.total_b_rle_u8)
                        } else {
                            (s.total_b_rle_u8, s.u1_b) < (bs.total_b_rle_u8, bs.u1_b)
                        }
                    }
                };
                if better {
                    best_cand = Some(((nd.lo, nd.hi), s));
                }
            }
            if let Some((iv, s)) = best_cand {
                chosen.push(iv);
                cur_best = Some(s);
            } else {
                break;
            }
            if MULTI_MS.contains(&step) {
                if let Some(s) = cur_best {
                    snapshots.push((step, s));
                }
            }
        }
        if let Some(last_s) = cur_best {
            for &tm in MULTI_MS {
                if !snapshots.iter().any(|&(m, _)| m == tm) {
                    snapshots.push((tm, last_s));
                }
            }
        }
        return snapshots;
    }

    struct PoolCand {
        lo: usize,
        hi: usize,
        cyc: Vec<(u32, u32)>,
    }
    let pool: Vec<PoolCand> = pool_nodes
        .iter()
        .map(|&idx| {
            let nd = &nodes[idx];
            let mut cyc = Vec::with_capacity(nd.hi - nd.lo);
            for r in nd.lo..nd.hi {
                cyc.push((model.cycle_pos[r], r as u32));
            }
            cyc.sort_unstable();
            PoolCand {
                lo: nd.lo,
                hi: nd.hi,
                cyc,
            }
        })
        .collect();

    let mut active: Vec<usize> = (0..pool.len()).collect();
    let mut state = IncrementalGreedy::new(model);
    let mut snapshots: Vec<(usize, SectionStats)> = Vec::new();
    let mut cur_best_stats: Option<SectionStats> = None;

    for step in 1..=max_m {
        if active.is_empty() {
            break;
        }
        let mut best_cand: Option<(usize, usize, SectionStats)> = None;
        for &pidx in &active {
            let cand = &pool[pidx];
            let ins = state.cur_intervals.partition_point(|&(lo, _)| lo < cand.lo);
            let s = if step == 1 {
                eval_single_interval_fast(model, cand.lo, cand.hi, sc)
            } else {
                let ins_off = if ins < state.cur_offs.len() {
                    state.cur_offs[ins]
                } else {
                    state.cur_cyc.len()
                };
                state.eval_add(cand.lo, &cand.cyc, ins_off)
            };
            let better = match &best_cand {
                None => true,
                Some((_, _, bs)) => {
                    if minimize_u1 {
                        (s.u1_b, s.total_b_rle_u8) < (bs.u1_b, bs.total_b_rle_u8)
                    } else {
                        (s.total_b_rle_u8, s.u1_b) < (bs.total_b_rle_u8, bs.u1_b)
                    }
                }
            };
            if better {
                best_cand = Some((pidx, ins, s));
            }
        }
        let Some((win_pidx, ins, s)) = best_cand else {
            break;
        };
        let cand = &pool[win_pidx];
        state.commit_add(cand.lo, cand.hi, &cand.cyc, ins);
        let (wlo, whi) = (cand.lo, cand.hi);
        active.retain(|&pidx| pool[pidx].hi <= wlo || whi <= pool[pidx].lo);

        cur_best_stats = Some(s);
        if MULTI_MS.contains(&step) {
            snapshots.push((step, s));
        }
    }

    if let Some(last_s) = cur_best_stats {
        for &tm in MULTI_MS {
            if !snapshots.iter().any(|&(m, _)| m == tm) {
                snapshots.push((tm, last_s));
            }
        }
    }
    snapshots
}

fn analyze_block(
    corpus: &'static str,
    raw: &RawBlock,
    run_q2: bool,
    run_greedy_q2: bool,
) -> BlockReport {
    let model = BwtModel::from_raw(raw);
    let nodes = build_composition_tree(&model.rmq.lcp);
    let mut sc = EvalScratch::default();

    // E1 exact baselines: top_1gram .. top_4gram
    let mut top_kgram_no_orig = [SectionStats::default(); 4];
    let mut top_kgram_with_orig = [SectionStats::default(); 4];
    for ki in 0..4 {
        let (lo, hi) = model.find_top_kgram_interval(ki + 1);
        top_kgram_no_orig[ki] = eval_single_interval_fast(&model, lo, hi, &mut sc);
        top_kgram_with_orig[ki] = eval_intervals_rmq(&model, &[(lo, hi)], true, &mut sc);
    }

    // Q1: evaluate EVERY branching context with k >= MIN_EXHAUSTIVE_K,
    // plus top RARE_TOP_M deepest/longest branching contexts with k in [2, MIN_EXHAUSTIVE_K).
    let mut eval_indices: Vec<usize> = Vec::new();
    let mut rare_indices: Vec<usize> = Vec::new();
    for (idx, nd) in nodes.iter().enumerate() {
        if nd.k() >= MIN_EXHAUSTIVE_K {
            eval_indices.push(idx);
        } else {
            rare_indices.push(idx);
        }
    }
    let eval_k64_nodes = eval_indices.len();
    rare_indices.sort_unstable_by(|&a, &b| {
        nodes[b]
            .depth
            .cmp(&nodes[a].depth)
            .then_with(|| nodes[b].k().cmp(&nodes[a].k()))
            .then_with(|| nodes[a].lo.cmp(&nodes[b].lo))
    });
    rare_indices.truncate(RARE_TOP_M);
    let eval_rare_nodes = rare_indices.len();

    let mut depth_buckets: [BucketBest; 7] = std::array::from_fn(|_| BucketBest::default());
    let mut freq_buckets: [BucketBest; 6] = std::array::from_fn(|_| BucketBest::default());

    let mut best_tot_u8: Option<(usize, SectionStats)> = None;
    let mut best_tot_flat: Option<(usize, SectionStats)> = None;
    let mut best_u1: Option<(usize, SectionStats)> = None;
    let mut best_spell: Option<(usize, SectionStats)> = None;
    let mut best_joint_gate: Option<(usize, SectionStats)> = None;
    let mut best_d2_tot_u8: Option<(usize, SectionStats)> = None;
    let mut best_d2_u1: Option<(usize, SectionStats)> = None;

    let mut node_stats_map: HashMap<usize, SectionStats> =
        HashMap::with_capacity(eval_k64_nodes + eval_rare_nodes);

    for &idx in eval_indices.iter().chain(rare_indices.iter()) {
        let nd = &nodes[idx];
        let s = eval_single_interval_fast(&model, nd.lo, nd.hi, &mut sc);
        node_stats_map.insert(idx, s);

        depth_buckets[depth_bucket(nd.depth)].observe(model.n, &s);
        freq_buckets[freq_bucket(s.k, model.n)].observe(model.n, &s);

        let passes_joint = (s.u1_b * 4 <= model.n) && (s.total_b_rle_u8 * 100 <= model.n * 60);

        if best_tot_u8
            .map(|(_, bs)| (s.total_b_rle_u8, s.u1_b) < (bs.total_b_rle_u8, bs.u1_b))
            .unwrap_or(true)
        {
            best_tot_u8 = Some((idx, s));
        }
        if best_tot_flat
            .map(|(_, bs)| (s.total_b_flat, s.u1_b) < (bs.total_b_flat, bs.u1_b))
            .unwrap_or(true)
        {
            best_tot_flat = Some((idx, s));
        }
        if best_u1
            .map(|(_, bs)| (s.u1_b, s.total_b_rle_u8) < (bs.u1_b, bs.total_b_rle_u8))
            .unwrap_or(true)
        {
            best_u1 = Some((idx, s));
        }
        if best_spell
            .map(|(_, bs)| (s.spelling_b, s.u1_b) < (bs.spelling_b, bs.u1_b))
            .unwrap_or(true)
        {
            best_spell = Some((idx, s));
        }
        if passes_joint
            && best_joint_gate
                .map(|(_, bs)| (s.total_b_rle_u8, s.u1_b) < (bs.total_b_rle_u8, bs.u1_b))
                .unwrap_or(true)
        {
            best_joint_gate = Some((idx, s));
        }
        if nd.depth >= 2 {
            if best_d2_tot_u8
                .map(|(_, bs)| (s.total_b_rle_u8, s.u1_b) < (bs.total_b_rle_u8, bs.u1_b))
                .unwrap_or(true)
            {
                best_d2_tot_u8 = Some((idx, s));
            }
            if best_d2_u1
                .map(|(_, bs)| (s.u1_b, s.total_b_rle_u8) < (bs.u1_b, bs.total_b_rle_u8))
                .unwrap_or(true)
            {
                best_d2_u1 = Some((idx, s));
            }
        }
    }

    let make_hit = |(idx, stats): (usize, SectionStats)| -> ContextHit {
        let nd = &nodes[idx];
        let preview = format_ctx_preview(&model.context_bytes(nd.lo, nd.depth.min(28)));
        ContextHit {
            depth: nd.depth,
            preview,
            stats,
        }
    };

    // Composition-chain descent from the largest depth-1 node (top_1gram) down best total_b_rle_u8 child
    let mut children_of: HashMap<usize, Vec<usize>> = HashMap::new();
    for (idx, nd) in nodes.iter().enumerate() {
        if let Some(p) = nd.parent {
            if node_stats_map.contains_key(&idx) {
                children_of.entry(p).or_default().push(idx);
            }
        }
    }
    let mut chain_steps = Vec::new();
    if let Some((start_idx, _)) = nodes
        .iter()
        .enumerate()
        .filter(|(idx, nd)| nd.parent.is_none() && node_stats_map.contains_key(idx))
        .max_by_key(|(_, nd)| nd.k())
    {
        let mut cur = start_idx;
        for _ in 0..8 {
            if let Some(&s) = node_stats_map.get(&cur) {
                chain_steps.push(make_hit((cur, s)));
            }
            let Some(chs) = children_of.get(&cur) else {
                break;
            };
            let next = chs.iter().copied().min_by_key(|&c| {
                let s = node_stats_map[&c];
                (s.total_b_rle_u8, s.u1_b)
            });
            match next {
                Some(nidx) => cur = nidx,
                None => break,
            }
        }
    }

    // Q2: Multi-context prefix-free antichains from composition tree
    let mut multi = Vec::new();
    if run_q2 {
        // Candidate lists among branching nodes with k >= MIN_EXHAUSTIVE_K
        let mut d2_by_k: Vec<usize> = eval_indices
            .iter()
            .copied()
            .filter(|&i| nodes[i].depth >= 2)
            .collect();
        d2_by_k.sort_unstable_by(|&a, &b| {
            nodes[b]
                .k()
                .cmp(&nodes[a].k())
                .then_with(|| nodes[a].lo.cmp(&nodes[b].lo))
        });

        // M1a: top-m disjoint branching contexts with |w| >= 2 by |I(w)|
        for &tm in MULTI_MS {
            let ivs = select_disjoint_top(&d2_by_k, &nodes, tm);
            if !ivs.is_empty() {
                let s = eval_intervals_rmq(&model, &ivs, false, &mut sc);
                multi.push(MultiResult {
                    selector: "M1a_top_d2_by_k",
                    m_target: tm,
                    stats: s,
                });
            }
        }

        // M1b: top-m disjoint non-whitespace branching contexts with |w| >= 2 by |I(w)|
        let d2_nonws_by_k: Vec<usize> = d2_by_k
            .iter()
            .copied()
            .filter(|&i| {
                let nd = &nodes[i];
                !is_all_whitespace(&model.context_bytes(nd.lo, nd.depth.min(32)))
            })
            .collect();
        for &tm in MULTI_MS {
            let ivs = select_disjoint_top(&d2_nonws_by_k, &nodes, tm);
            if !ivs.is_empty() {
                let s = eval_intervals_rmq(&model, &ivs, false, &mut sc);
                multi.push(MultiResult {
                    selector: "M1b_top_d2_nonws_by_k",
                    m_target: tm,
                    stats: s,
                });
            }
        }

        // M1c: top-m disjoint branching contexts with |w| >= 2 by branch-point score |I(w)| * |w|
        let mut d2_by_kw: Vec<usize> = d2_by_k.clone();
        d2_by_kw.sort_unstable_by(|&a, &b| {
            let sa = (nodes[a].k() as u64) * (nodes[a].depth as u64);
            let sb = (nodes[b].k() as u64) * (nodes[b].depth as u64);
            sb.cmp(&sa).then_with(|| nodes[a].lo.cmp(&nodes[b].lo))
        });
        for &tm in MULTI_MS {
            let ivs = select_disjoint_top(&d2_by_kw, &nodes, tm);
            if !ivs.is_empty() {
                let s = eval_intervals_rmq(&model, &ivs, false, &mut sc);
                multi.push(MultiResult {
                    selector: "M1c_top_d2_by_k_times_d",
                    m_target: tm,
                    stats: s,
                });
            }
        }

        // M2a / M2b: Greedy total-byte and U_1 oracles over top-256 branching pools
        if run_greedy_q2 {
            let pool_d2: Vec<usize> = d2_by_k.iter().copied().take(GREEDY_POOL_SIZE).collect();
            for (tm, s) in run_greedy_cut(&model, &pool_d2, &nodes, 64, false, &mut sc) {
                multi.push(MultiResult {
                    selector: "M2a_greedy_tot_d2",
                    m_target: tm,
                    stats: s,
                });
            }

            let mut d1_by_k: Vec<usize> = eval_indices.clone();
            d1_by_k.sort_unstable_by(|&a, &b| {
                nodes[b]
                    .k()
                    .cmp(&nodes[a].k())
                    .then_with(|| nodes[a].lo.cmp(&nodes[b].lo))
            });
            let pool_d1: Vec<usize> = d1_by_k.iter().copied().take(GREEDY_POOL_SIZE).collect();
            for (tm, s) in run_greedy_cut(&model, &pool_d1, &nodes, 64, false, &mut sc) {
                multi.push(MultiResult {
                    selector: "M2b_greedy_tot_d1",
                    m_target: tm,
                    stats: s,
                });
            }
            for (tm, s) in run_greedy_cut(&model, &pool_d1, &nodes, 64, true, &mut sc) {
                multi.push(MultiResult {
                    selector: "M2c_greedy_u1_d1",
                    m_target: tm,
                    stats: s,
                });
            }
        }
    }

    BlockReport {
        corpus,
        block_idx: raw.idx,
        n: model.n,
        r_orig: model.r_orig,
        open_admitted: model.open_admitted,
        num_cycles: model.num_cycles,
        is_primitive: model.is_primitive,
        total_tree_nodes: nodes.len(),
        eval_k64_nodes,
        eval_rare_nodes,
        top_kgram_no_orig,
        top_kgram_with_orig,
        best_tot_u8: make_hit(best_tot_u8.expect("non-empty tree")),
        best_tot_flat: make_hit(best_tot_flat.expect("non-empty tree")),
        best_u1: make_hit(best_u1.expect("non-empty tree")),
        best_spell: make_hit(best_spell.expect("non-empty tree")),
        best_joint_gate: best_joint_gate.map(make_hit),
        best_d2_tot_u8: best_d2_tot_u8.map(make_hit),
        best_d2_u1: best_d2_u1.map(make_hit),
        depth_buckets,
        freq_buckets,
        chain_steps,
        multi,
    }
}

#[derive(Default, Clone, Copy)]
struct AggStats {
    n: usize,
    r_orig: usize,
    k: usize,
    sigma_d: usize,
    r_d: usize,
    spelling_b: usize,
    u1_b: usize,
    u1_vis: usize,
    one_b_vis: usize,
    routing_b_flat: usize,
    routing_b_rle_u8: usize,
    routing_b_rle_1b: usize,
    dict_b_csr32: usize,
    total_b_flat: usize,
    total_b_rle_u8: usize,
    total_b_rle_1b: usize,
    wide_flat_blks: usize,
    wide_rle_blks: usize,
    blks: usize,
}

impl AggStats {
    fn add(&mut self, n: usize, r_orig: usize, s: &SectionStats) {
        self.n += n;
        self.r_orig += r_orig;
        self.k += s.k;
        self.sigma_d += s.sigma_d;
        self.r_d += s.r_d;
        self.spelling_b += s.spelling_b;
        self.u1_b += s.u1_b;
        self.u1_vis += s.u1_vis;
        self.one_b_vis += s.one_b_vis;
        self.routing_b_flat += s.routing_b_flat;
        self.routing_b_rle_u8 += s.routing_b_rle_u8;
        self.routing_b_rle_1b += s.routing_b_rle_1b;
        self.dict_b_csr32 += s.dict_b_csr32;
        self.total_b_flat += s.total_b_flat;
        self.total_b_rle_u8 += s.total_b_rle_u8;
        self.total_b_rle_1b += s.total_b_rle_1b;
        self.wide_flat_blks += usize::from(s.wide_flat);
        self.wide_rle_blks += usize::from(s.wide_rle);
        self.blks += 1;
    }

    fn u1_n(&self) -> f64 {
        self.u1_b as f64 / self.n as f64
    }
    fn spell_n(&self) -> f64 {
        self.spelling_b as f64 / self.n as f64
    }
    fn tot_u8_n(&self) -> f64 {
        self.total_b_rle_u8 as f64 / self.n as f64
    }
    fn tot_1b_n(&self) -> f64 {
        self.total_b_rle_1b as f64 / self.n as f64
    }
    fn tot_flat_n(&self) -> f64 {
        self.total_b_flat as f64 / self.n as f64
    }
    fn rout_u8_n(&self) -> f64 {
        self.routing_b_rle_u8 as f64 / self.n as f64
    }
    fn rd_k(&self) -> f64 {
        self.r_d as f64 / self.k as f64
    }
    fn sd_k(&self) -> f64 {
        self.sigma_d as f64 / self.k as f64
    }
    fn k_n(&self) -> f64 {
        self.k as f64 / self.n as f64
    }
    fn mean_len(&self) -> f64 {
        self.n as f64 / self.k as f64
    }
    fn pass_gate(&self) -> bool {
        self.u1_b * 4 <= self.n && self.total_b_rle_u8 * 100 <= self.n * 60
    }
}

fn process_corpus_parallel(
    corpus: &'static str,
    blocks: &[RawBlock],
    run_q2: bool,
    greedy_indices: &[bool],
) -> Vec<BlockReport> {
    let n_threads = std::thread::available_parallelism()
        .map(|v| v.get())
        .unwrap_or(2)
        .min(blocks.len().max(1));
    let mut results: Vec<Option<BlockReport>> = (0..blocks.len()).map(|_| None).collect();
    let chunk = blocks.len().div_ceil(n_threads);

    std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for t in 0..n_threads {
            let start = t * chunk;
            let end = (start + chunk).min(blocks.len());
            if start >= end {
                continue;
            }
            handles.push(scope.spawn(move || {
                let mut local = Vec::with_capacity(end - start);
                for i in start..end {
                    let rep = analyze_block(corpus, &blocks[i], run_q2, greedy_indices[i]);
                    local.push((i, rep));
                }
                local
            }));
        }
        for h in handles {
            for (i, rep) in h.join().expect("worker panic") {
                results[i] = Some(rep);
            }
        }
    });
    results.into_iter().map(|r| r.unwrap()).collect()
}

fn run_census(docs_path: &str, src_path: &str, json_path: &str, wiki_path: &str, out_dir: &str) {
    std::fs::create_dir_all(out_dir).expect("create out dir");

    let docs_blocks = load_blocks(docs_path, Some(EXPECTED_SHA_DOCS), false);
    let src_blocks = load_blocks(src_path, Some(EXPECTED_SHA_SRC), false);
    let json_blocks = load_blocks(json_path, Some(EXPECTED_SHA_JSON), false);
    let wiki_blocks = load_blocks(wiki_path, Some(EXPECTED_SHA_WIKI), true);

    assert_eq!(docs_blocks.len(), 13, "expected 13 docs_md blocks");
    assert_eq!(src_blocks.len(), 10, "expected 10 src_rs blocks");
    assert_eq!(json_blocks.len(), 11, "expected 11 repo_json blocks");
    assert_eq!(
        wiki_blocks.len(),
        116,
        "expected 116 held-out wikidata blocks"
    );

    let docs_greedy = vec![true; docs_blocks.len()];
    let src_greedy = vec![true; src_blocks.len()];
    let json_greedy = vec![true; json_blocks.len()];
    // On Wikidata (116 blocks), run greedy Q2 on 20 evenly spaced blocks + M1a/b/c on all 116
    let mut wiki_greedy = vec![false; wiki_blocks.len()];
    for j in 0..20 {
        wiki_greedy[(j * wiki_blocks.len()) / 20] = true;
    }

    eprintln!("Analyzing docs_md (13 blocks)...");
    let docs_reps = process_corpus_parallel("docs_md", &docs_blocks, true, &docs_greedy);
    eprintln!("Analyzing src_rs (10 blocks)...");
    let src_reps = process_corpus_parallel("src_rs", &src_blocks, true, &src_greedy);
    eprintln!("Analyzing repo_json (11 blocks)...");
    let json_reps = process_corpus_parallel("repo_json", &json_blocks, true, &json_greedy);
    eprintln!("Analyzing wikidata (116 held-out blocks)...");
    let wiki_reps = process_corpus_parallel("wikidata", &wiki_blocks, true, &wiki_greedy);
    eprintln!("All 150 blocks analyzed.");

    // -----------------------------------------------------------------------
    // E1 Exactness Parity Gate against prior immutable receipts
    // -----------------------------------------------------------------------
    let wiki_top3_k: usize = wiki_reps.iter().map(|r| r.top_kgram_no_orig[2].k).sum();
    let wiki_top3_sd: usize = wiki_reps
        .iter()
        .map(|r| r.top_kgram_no_orig[2].sigma_d)
        .sum();
    let wiki_top3_rd: usize = wiki_reps.iter().map(|r| r.top_kgram_no_orig[2].r_d).sum();
    assert_eq!(
        wiki_top3_k, 2_831_933,
        "E1 FAIL: wikidata top_3gram k={wiki_top3_k} != 2831933"
    );
    assert_eq!(
        wiki_top3_sd, 422_571,
        "E1 FAIL: wikidata top_3gram sigma_D={wiki_top3_sd} != 422571"
    );
    assert_eq!(
        wiki_top3_rd, 741_399,
        "E1 FAIL: wikidata top_3gram r_D={wiki_top3_rd} != 741399"
    );

    // Check kgram-flat-frontier (#2109) exact visits and U_1 bytes on dense corpora
    type DenseE1Row<'a> = (&'a str, &'a [BlockReport], [(usize, usize); 4]);
    let expected_dense_e1: [DenseE1Row<'_>; 3] = [
        (
            "docs_md",
            &docs_reps,
            [
                (1_590_199, 3_225_496),
                (220_873, 10_300_591),
                (99_204, 11_230_515),
                (78_034, 11_268_362),
            ],
        ),
        (
            "src_rs",
            &src_reps,
            [
                (1_687_820, 2_148_243),
                (578_704, 6_263_821),
                (385_462, 6_376_261),
                (192_238, 6_490_297),
            ],
        ),
        (
            "repo_json",
            &json_reps,
            [
                (1_482_020, 2_867_334),
                (472_611, 7_335_363),
                (285_119, 7_551_298),
                (161_973, 7_669_448),
            ],
        ),
    ];
    for &(cname, reps, exp) in &expected_dense_e1 {
        for ki in 0..4 {
            let vis: usize = reps.iter().map(|r| r.top_kgram_with_orig[ki].k).sum();
            let u1: usize = reps.iter().map(|r| r.top_kgram_with_orig[ki].u1_b).sum();
            let (exp_vis, exp_u1) = exp[ki];
            assert_eq!(
                vis,
                exp_vis,
                "E1 FAIL: {cname} top_{}gram visits={vis} != {exp_vis}",
                ki + 1
            );
            assert_eq!(
                u1,
                exp_u1,
                "E1 FAIL: {cname} top_{}gram u1_b={u1} != {exp_u1}",
                ki + 1
            );
        }
    }

    // Verify all 150 real blocks are single-cycle and check primitivity
    let all_corpora: [(&str, &[BlockReport]); 4] = [
        ("docs_md", &docs_reps),
        ("src_rs", &src_reps),
        ("repo_json", &json_reps),
        ("wikidata", &wiki_reps),
    ];
    for &(cname, reps) in &all_corpora {
        let non_single = reps.iter().filter(|r| r.num_cycles != 1).count();
        let non_prim = reps.iter().filter(|r| !r.is_primitive).count();
        println!(
            "E1 [{cname}]: {} blocks, non_single_cycle={non_single}, non_primitive={non_prim}",
            reps.len()
        );
    }
    println!(
        "E1 PARITY PASS: wikidata top_3gram k={wiki_top3_k} sigma_D={wiki_top3_sd} r_D={wiki_top3_rd}; docs_md/src_rs/repo_json top_1..4gram exact match"
    );

    // -----------------------------------------------------------------------
    // Write raw per-block Q1/Q3 TSV
    // -----------------------------------------------------------------------
    let blocks_tsv = Path::new(out_dir).join("q1_q3_blocks.tsv");
    let mut bw = BufWriter::new(File::create(&blocks_tsv).expect("create blocks tsv"));
    writeln!(
        bw,
        "corpus\tblock_idx\tn\tr_orig\tr_over_n\topen_admitted\ttree_nodes\teval_k64\teval_rare\t\
         top3_u1_n\ttop3_tot_u8_n\ttop3_rd_k\t\
         best_u8_depth\tbest_u8_k\tbest_u8_u1_n\tbest_u8_spell_n\tbest_u8_rout_u8_n\tbest_u8_tot_u8_n\tbest_u8_tot_1b_n\tbest_u8_tot_flat_n\tbest_u8_rd_k\tbest_u8_sd_k\tbest_u8_ctx\t\
         best_u1_depth\tbest_u1_k\tbest_u1_u1_n\tbest_u1_tot_u8_n\tbest_u1_ctx\t\
         best_d2_depth\tbest_d2_k\tbest_d2_u1_n\tbest_d2_tot_u8_n\tbest_d2_ctx\t\
         best_joint_pass\tbest_joint_depth\tbest_joint_tot_u8_n\t\
         m2b_m64_u1_n\tm2b_m64_tot_u8_n\tm2c_m64_u1_n\tm2c_m64_tot_u8_n"
    )
    .unwrap();

    for &(_, reps) in &all_corpora {
        for r in reps {
            let nf = r.n as f64;
            let t3 = &r.top_kgram_no_orig[2];
            let bu8 = &r.best_tot_u8;
            let bu1 = &r.best_u1;
            let (d2_d, d2_k, d2_u1, d2_tot, d2_ctx) = match &r.best_d2_tot_u8 {
                Some(h) => (
                    h.depth,
                    h.stats.k,
                    h.stats.u1_b as f64 / nf,
                    h.stats.total_b_rle_u8 as f64 / nf,
                    h.preview.as_str(),
                ),
                None => (0, 0, 1.0, 9.9, "-"),
            };
            let (jp, jd, jtot) = match &r.best_joint_gate {
                Some(h) => (1, h.depth, h.stats.total_b_rle_u8 as f64 / nf),
                None => (0, 0, 9.9),
            };
            let m2b64 = r
                .multi
                .iter()
                .find(|m| m.selector == "M2b_greedy_tot_d1" && m.m_target == 64);
            let m2c64 = r
                .multi
                .iter()
                .find(|m| m.selector == "M2c_greedy_u1_d1" && m.m_target == 64);
            let (m2b_u1, m2b_tot) = match m2b64 {
                Some(m) => (
                    format!("{:.6}", m.stats.u1_b as f64 / nf),
                    format!("{:.6}", m.stats.total_b_rle_u8 as f64 / nf),
                ),
                None => ("NA".to_string(), "NA".to_string()),
            };
            let (m2c_u1, m2c_tot) = match m2c64 {
                Some(m) => (
                    format!("{:.6}", m.stats.u1_b as f64 / nf),
                    format!("{:.6}", m.stats.total_b_rle_u8 as f64 / nf),
                ),
                None => ("NA".to_string(), "NA".to_string()),
            };

            writeln!(
                bw,
                "{}\t{}\t{}\t{}\t{:.6}\t{}\t{}\t{}\t{}\t\
                 {:.6}\t{:.6}\t{:.6}\t\
                 {}\t{}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{}\t\
                 {}\t{}\t{:.6}\t{:.6}\t{}\t\
                 {}\t{}\t{:.6}\t{:.6}\t{}\t\
                 {}\t{}\t{:.6}\t\
                 {}\t{}\t{}\t{}",
                r.corpus,
                r.block_idx,
                r.n,
                r.r_orig,
                r.r_orig as f64 / nf,
                usize::from(r.open_admitted),
                r.total_tree_nodes,
                r.eval_k64_nodes,
                r.eval_rare_nodes,
                t3.u1_b as f64 / nf,
                t3.total_b_rle_u8 as f64 / nf,
                t3.r_d as f64 / t3.k as f64,
                bu8.depth,
                bu8.stats.k,
                bu8.stats.u1_b as f64 / nf,
                bu8.stats.spelling_b as f64 / nf,
                bu8.stats.routing_b_rle_u8 as f64 / nf,
                bu8.stats.total_b_rle_u8 as f64 / nf,
                bu8.stats.total_b_rle_1b as f64 / nf,
                bu8.stats.total_b_flat as f64 / nf,
                bu8.stats.r_d as f64 / bu8.stats.k as f64,
                bu8.stats.sigma_d as f64 / bu8.stats.k as f64,
                bu8.preview,
                bu1.depth,
                bu1.stats.k,
                bu1.stats.u1_b as f64 / nf,
                bu1.stats.total_b_rle_u8 as f64 / nf,
                bu1.preview,
                d2_d,
                d2_k,
                d2_u1,
                d2_tot,
                d2_ctx,
                jp,
                jd,
                jtot,
                m2b_u1,
                m2b_tot,
                m2c_u1,
                m2c_tot,
            )
            .unwrap();
        }
    }
    bw.flush().unwrap();

    // -----------------------------------------------------------------------
    // Write Q1 corpus summary TSV
    // -----------------------------------------------------------------------
    let q1_tsv = Path::new(out_dir).join("q1_summary.tsv");
    let mut q1w = BufWriter::new(File::create(&q1_tsv).expect("create q1 summary"));
    writeln!(
        q1w,
        "corpus\tarm\tblks\tn\tr_orig_n\tk\tk_n\tmean_len\tsigma_d\tsd_k\tr_d\trd_k\t\
         u1_n\tspell_n\trout_u8_n\ttot_u8_n\ttot_1b_n\ttot_flat_n\tpass_gate"
    )
    .unwrap();

    println!("\n=== Q1: Single-Context Composition Tree Census ===");
    for &(cname, reps) in &all_corpora {
        type ArmGetter = fn(&BlockReport) -> Option<&SectionStats>;
        let arms: [(&str, ArmGetter); 10] = [
            ("top_1gram", |r| Some(&r.top_kgram_no_orig[0])),
            ("top_2gram", |r| Some(&r.top_kgram_no_orig[1])),
            ("top_3gram", |r| Some(&r.top_kgram_no_orig[2])),
            ("top_4gram", |r| Some(&r.top_kgram_no_orig[3])),
            ("oracle_best_tot_u8", |r| Some(&r.best_tot_u8.stats)),
            ("oracle_best_tot_flat", |r| Some(&r.best_tot_flat.stats)),
            ("oracle_best_u1", |r| Some(&r.best_u1.stats)),
            ("oracle_best_spell", |r| Some(&r.best_spell.stats)),
            ("oracle_best_d2_tot_u8", |r| {
                r.best_d2_tot_u8.as_ref().map(|h| &h.stats)
            }),
            ("oracle_best_d2_u1", |r| {
                r.best_d2_u1.as_ref().map(|h| &h.stats)
            }),
        ];
        for (aname, getter) in &arms {
            let mut agg = AggStats::default();
            for r in reps {
                if let Some(s) = getter(r) {
                    agg.add(r.n, r.r_orig, s);
                }
            }
            writeln!(
                q1w,
                "{cname}\t{aname}\t{}\t{}\t{:.6}\t{}\t{:.6}\t{:.2}\t{}\t{:.6}\t{}\t{:.6}\t\
                 {:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{}",
                agg.blks,
                agg.n,
                agg.r_orig as f64 / agg.n as f64,
                agg.k,
                agg.k_n(),
                agg.mean_len(),
                agg.sigma_d,
                agg.sd_k(),
                agg.r_d,
                agg.rd_k(),
                agg.u1_n(),
                agg.spell_n(),
                agg.rout_u8_n(),
                agg.tot_u8_n(),
                agg.tot_1b_n(),
                agg.tot_flat_n(),
                usize::from(agg.pass_gate()),
            )
            .unwrap();
            println!(
                "  {cname:9} | {aname:22} | r/n={:.4} | k/n={:5.2}% | rD/k={:.3} | U1/n={:5.2}% | spell/n={:.3} | rout_u8/n={:.3} | tot_u8/n={:.3} | tot_1b/n={:.3} | flat/n={:.3} | {}",
                agg.r_orig as f64 / agg.n as f64,
                100.0 * agg.k_n(),
                agg.rd_k(),
                100.0 * agg.u1_n(),
                agg.spell_n(),
                agg.rout_u8_n(),
                agg.tot_u8_n(),
                agg.tot_1b_n(),
                agg.tot_flat_n(),
                if agg.pass_gate() { "PASS" } else { "FAIL" },
            );
        }
        let joint_blks = reps.iter().filter(|r| r.best_joint_gate.is_some()).count();
        println!(
            "  {cname:9} | joint-gate passing blocks (single context): {joint_blks} / {}",
            reps.len()
        );
    }
    q1w.flush().unwrap();

    // -----------------------------------------------------------------------
    // Write Q1 depth & frequency profiles + chain descent TSV
    // -----------------------------------------------------------------------
    let prof_tsv = Path::new(out_dir).join("q1_profiles.tsv");
    let mut pw = BufWriter::new(File::create(&prof_tsv).expect("create profiles tsv"));
    writeln!(
        pw,
        "corpus\taxis\tbucket\tnode_count\tmin_u1_n\tmin_spell_n\tmin_tot_u8_n\tmean_rd_k\tmean_sd_k"
    )
    .unwrap();
    for &(cname, reps) in &all_corpora {
        let mut db: [BucketBest; 7] = std::array::from_fn(|_| BucketBest::default());
        let mut fb: [BucketBest; 6] = std::array::from_fn(|_| BucketBest::default());
        for r in reps {
            for i in 0..7 {
                db[i].merge(&r.depth_buckets[i]);
            }
            for i in 0..6 {
                fb[i].merge(&r.freq_buckets[i]);
            }
        }
        for i in 0..7 {
            let b = &db[i];
            if b.count > 0 {
                writeln!(
                    pw,
                    "{cname}\tdepth\t{}\t{}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}",
                    DEPTH_BUCKET_NAMES[i],
                    b.count,
                    b.min_u1_n,
                    b.min_spell_n,
                    b.min_tot_u8_n,
                    b.sum_rd_k / b.count as f64,
                    b.sum_sd_k / b.count as f64,
                )
                .unwrap();
            }
        }
        for i in 0..6 {
            let b = &fb[i];
            if b.count > 0 {
                writeln!(
                    pw,
                    "{cname}\tfreq\t{}\t{}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}",
                    FREQ_BUCKET_NAMES[i],
                    b.count,
                    b.min_u1_n,
                    b.min_spell_n,
                    b.min_tot_u8_n,
                    b.sum_rd_k / b.count as f64,
                    b.sum_sd_k / b.count as f64,
                )
                .unwrap();
            }
        }
    }
    pw.flush().unwrap();

    // Chain descent log (first 3 blocks of each corpus)
    let chain_tsv = Path::new(out_dir).join("q1_chain_descent.tsv");
    let mut cw = BufWriter::new(File::create(&chain_tsv).expect("create chain tsv"));
    writeln!(
        cw,
        "corpus\tblock_idx\tstep\tdepth\tk\tk_n\trd_k\tsd_k\tu1_n\tspell_n\ttot_u8_n\tctx"
    )
    .unwrap();
    for &(cname, reps) in &all_corpora {
        for r in reps.iter().take(3) {
            let nf = r.n as f64;
            for (step, h) in r.chain_steps.iter().enumerate() {
                writeln!(
                    cw,
                    "{cname}\t{}\t{step}\t{}\t{}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{}",
                    r.block_idx,
                    h.depth,
                    h.stats.k,
                    h.stats.k as f64 / nf,
                    h.stats.r_d as f64 / h.stats.k as f64,
                    h.stats.sigma_d as f64 / h.stats.k as f64,
                    h.stats.u1_b as f64 / nf,
                    h.stats.spelling_b as f64 / nf,
                    h.stats.total_b_rle_u8 as f64 / nf,
                    h.preview,
                )
                .unwrap();
            }
        }
    }
    cw.flush().unwrap();

    // -----------------------------------------------------------------------
    // Write Q2 multi-context summary TSV
    // -----------------------------------------------------------------------
    let q2_tsv = Path::new(out_dir).join("q2_multi_summary.tsv");
    let mut q2w = BufWriter::new(File::create(&q2_tsv).expect("create q2 tsv"));
    writeln!(
        q2w,
        "corpus\tselector\tm_target\tblks\tn\tk\tk_n\tmean_len\tsigma_d\tr_d\trd_k\t\
         u1_n\tspell_n\trout_u8_n\ttot_u8_n\ttot_1b_n\ttot_flat_n\tpass_gate"
    )
    .unwrap();

    let selectors = [
        "M1a_top_d2_by_k",
        "M1b_top_d2_nonws_by_k",
        "M1c_top_d2_by_k_times_d",
        "M2a_greedy_tot_d2",
        "M2b_greedy_tot_d1",
        "M2c_greedy_u1_d1",
    ];
    println!("\n=== Q2: Multi-Context Prefix-Free Composition-Tree Cuts ===");
    for &(cname, reps) in &all_corpora {
        for &sel in &selectors {
            for &tm in MULTI_MS {
                let mut agg = AggStats::default();
                for r in reps {
                    if let Some(mr) = r
                        .multi
                        .iter()
                        .find(|x| x.selector == sel && x.m_target == tm)
                    {
                        agg.add(r.n, r.r_orig, &mr.stats);
                    }
                }
                if agg.blks == 0 {
                    continue;
                }
                writeln!(
                    q2w,
                    "{cname}\t{sel}\t{tm}\t{}\t{}\t{}\t{:.6}\t{:.2}\t{}\t{}\t{:.6}\t\
                     {:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{}",
                    agg.blks,
                    agg.n,
                    agg.k,
                    agg.k_n(),
                    agg.mean_len(),
                    agg.sigma_d,
                    agg.r_d,
                    agg.rd_k(),
                    agg.u1_n(),
                    agg.spell_n(),
                    agg.rout_u8_n(),
                    agg.tot_u8_n(),
                    agg.tot_1b_n(),
                    agg.tot_flat_n(),
                    usize::from(agg.pass_gate()),
                )
                .unwrap();
                if matches!(tm, 4 | 16 | 64) {
                    println!(
                        "  {cname:9} | {sel:23} m={tm:2} (b={:3}) | k/n={:5.2}% | rD/k={:.3} | U1/n={:5.2}% | spell/n={:.3} | rout/n={:.3} | tot_u8/n={:.3} | 1b/n={:.3} | {}",
                        agg.blks,
                        100.0 * agg.k_n(),
                        agg.rd_k(),
                        100.0 * agg.u1_n(),
                        agg.spell_n(),
                        agg.rout_u8_n(),
                        agg.tot_u8_n(),
                        agg.tot_1b_n(),
                        if agg.pass_gate() { "PASS" } else { "FAIL" },
                    );
                }
            }
        }
    }
    q2w.flush().unwrap();
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage:\n  selftest\n  build-wikidata WINDOWS_DIR OUT.bz2\n  census --docs P --src P --json P --wikidata P --out-dir D");
        std::process::exit(2);
    }
    match args[1].as_str() {
        "selftest" => run_selftest(),
        "build-wikidata" => {
            assert_eq!(args.len(), 4, "build-wikidata WINDOWS_DIR OUT.bz2");
            build_wikidata_corpus(&args[2], &args[3]);
        }
        "census" => {
            let mut docs = None;
            let mut src = None;
            let mut json = None;
            let mut wiki = None;
            let mut out_dir = None;
            let mut i = 2;
            while i + 1 < args.len() {
                match args[i].as_str() {
                    "--docs" => docs = Some(args[i + 1].clone()),
                    "--src" => src = Some(args[i + 1].clone()),
                    "--json" => json = Some(args[i + 1].clone()),
                    "--wikidata" => wiki = Some(args[i + 1].clone()),
                    "--out-dir" => out_dir = Some(args[i + 1].clone()),
                    other => panic!("unknown arg {other}"),
                }
                i += 2;
            }
            run_census(
                &docs.expect("--docs"),
                &src.expect("--src"),
                &json.expect("--json"),
                &wiki.expect("--wikidata"),
                &out_dir.expect("--out-dir"),
            );
        }
        other => panic!("unknown command {other}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_known_vector() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn e0_synthetic_oracle_suite() {
        run_selftest();
    }
}
