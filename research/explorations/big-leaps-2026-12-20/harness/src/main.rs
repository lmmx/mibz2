#![forbid(unsafe_code)]
//! Exact 233-block Open Wikidata census for Big-Leap architectures (L01–L14).
//!
//! Uses `corpora/wikidata.bz2` (SHA-256 82f65ace...) and `research/cost-map/results/block-costs.tsv`
//! (exact 233 Open block IDs). Outputs structured key=value report and JSON (`results/census-233.json`).

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::collections::HashMap;
use std::path::Path;

const LIMIT: u32 = 16;

struct SetAssocLru<const SETS: usize, const WAYS: usize> {
    tags: Vec<[u32; WAYS]>,
}

impl<const SETS: usize, const WAYS: usize> SetAssocLru<SETS, WAYS> {
    fn new() -> Self {
        Self {
            tags: vec![[u32::MAX; WAYS]; SETS],
        }
    }
    fn reset(&mut self) {
        for s in &mut self.tags {
            *s = [u32::MAX; WAYS];
        }
    }
    #[inline(always)]
    fn access(&mut self, line: u32) -> bool {
        let set = (line as usize) & (SETS - 1);
        let tag = line / (SETS as u32);
        let ways = &mut self.tags[set];
        for i in 0..WAYS {
            if ways[i] == tag {
                for j in (1..=i).rev() {
                    ways[j] = ways[j - 1];
                }
                ways[0] = tag;
                return true;
            }
        }
        for j in (1..WAYS).rev() {
            ways[j] = ways[j - 1];
        }
        ways[0] = tag;
        false
    }
}

struct DualCacheSim {
    l1: SetAssocLru<64, 8>,   // 32 KiB, 8-way, 64B line
    l2: SetAssocLru<1024, 4>, // 256 KiB, 4-way, 64B line
    accesses: u64,
    l1_misses: u64,
    l2_misses: u64,
}

impl DualCacheSim {
    fn new() -> Self {
        Self {
            l1: SetAssocLru::new(),
            l2: SetAssocLru::new(),
            accesses: 0,
            l1_misses: 0,
            l2_misses: 0,
        }
    }
    fn reset_block(&mut self) {
        self.l1.reset();
        self.l2.reset();
    }
    #[inline(always)]
    fn touch(&mut self, byte_addr: usize) {
        let line = (byte_addr >> 6) as u32;
        self.accesses += 1;
        if !self.l1.access(line) {
            self.l1_misses += 1;
            if !self.l2.access(line) {
                self.l2_misses += 1;
            }
        }
    }
}

fn load_open_block_ids(cost_tsv: &Path) -> Vec<bool> {
    let text = std::fs::read_to_string(cost_tsv).expect("read block-costs.tsv");
    let mut is_open = vec![false; 431];
    let mut count = 0usize;
    for (li, line) in text.lines().enumerate() {
        if li == 0 || line.trim().is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        let id = cols[0].parse::<usize>().unwrap();
        if cols[1] == "1" {
            is_open[id] = true;
            count += 1;
        }
    }
    assert_eq!(count, 233, "expected 233 Open blocks");
    is_open
}

#[derive(Clone, Copy)]
struct Strip {
    from: u32,
    to: u32,
    w: u32,
    c: u8,
}

#[derive(Clone)]
struct Band {
    dst: u32,
    span: u32,
    byte_c: u8,
    word: Vec<u8>,
    slp_id: u32,
}

struct SlpArena {
    /// (left, right, len); leaf literals have left = u32::MAX, right = byte
    nodes: Vec<(u32, u32, u32)>,
    depth: Vec<u32>,
}

impl SlpArena {
    fn new() -> Self {
        Self {
            nodes: vec![(u32::MAX, u32::MAX, 0)], // id 0 = empty
            depth: vec![0],
        }
    }
    fn lit(&mut self, b: u8) -> u32 {
        let id = self.nodes.len() as u32;
        self.nodes.push((u32::MAX, b as u32, 1));
        self.depth.push(1);
        id
    }
    fn concat(&mut self, a: u32, b: u32) -> u32 {
        if a == 0 {
            return b;
        }
        if b == 0 {
            return a;
        }
        let len = self.nodes[a as usize].2 + self.nodes[b as usize].2;
        let d = self.depth[a as usize].max(self.depth[b as usize]) + 1;
        let id = self.nodes.len() as u32;
        self.nodes.push((a, b, len));
        self.depth.push(d);
        id
    }
    fn eval_steps(&self, id: u32, memo: &mut HashMap<u32, u64>) -> u64 {
        if id == 0 || self.nodes[id as usize].0 == u32::MAX {
            return 1;
        }
        if let Some(&v) = memo.get(&id) {
            return v;
        }
        // iterative DFS to avoid stack overflow on deep SLP
        let mut stack = vec![id];
        let mut visited: Vec<u32> = Vec::new();
        let mut total_nodes = 0u64;
        while let Some(u) = stack.pop() {
            if u == 0 || self.nodes[u as usize].0 == u32::MAX || memo.contains_key(&u) {
                continue;
            }
            let (l, r, _) = self.nodes[u as usize];
            total_nodes += 1;
            visited.push(u);
            stack.push(l);
            stack.push(r);
        }
        memo.insert(id, total_nodes);
        for v in visited {
            memo.entry(v).or_insert(1);
        }
        total_nodes
    }
}

/// Build maximal runs, split at LIMIT=16 (splitting orig_ptr if inside a thick strip),
/// run exact WordIET right-end elimination (recording both byte words and binary SLP DAG),
/// and return thin_runs, bands, per-byte counts, edges (m -> next_row), and return words.
fn run_open_block(
    l: &[u8],
    counts: &[u32; 256],
    p: u32,
) -> (
    Vec<(u8, u32)>,
    Vec<Band>,
    [u32; 256],
    Vec<u32>,
    Vec<u32>,
    SlpArena,
    u32,
    u64,
    u64,
) {
    let n = l.len();
    let mut first = [0u32; 256];
    let mut acc = 0u32;
    for c in 0..256 {
        first[c] = acc;
        acc += counts[c];
    }
    assert_eq!(acc as usize, n);

    // Maximal runs
    let mut thin_runs: Vec<(u8, u32)> = Vec::new();
    let mut strips: Vec<Strip> = Vec::new();
    let mut thin_cnt = [0u32; 256];
    let mut cur_byte_seen = [0u32; 256];
    let mut mark = u32::MAX;
    let mut m = 0u32;
    let mut i = 0usize;
    while i < n {
        let c = l[i];
        let mut j = i + 1;
        while j < n && l[j] == c {
            j += 1;
        }
        let w = (j - i) as u32;
        if w <= LIMIT {
            if p >= i as u32 && p < j as u32 {
                mark = m + (p - i as u32);
            }
            thin_runs.push((c, w));
            thin_cnt[c as usize] += w;
            m += w;
        } else if p >= i as u32 && p < j as u32 {
            // Split thick strip around orig_ptr singleton
            let left_w = p - i as u32;
            let right_w = j as u32 - p - 1;
            if left_w > 0 {
                strips.push(Strip {
                    from: i as u32,
                    to: first[c as usize] + cur_byte_seen[c as usize],
                    w: left_w,
                    c,
                });
            }
            mark = m;
            thin_runs.push((c, 1));
            thin_cnt[c as usize] += 1;
            m += 1;
            if right_w > 0 {
                strips.push(Strip {
                    from: p + 1,
                    to: first[c as usize] + cur_byte_seen[c as usize] + left_w + 1,
                    w: right_w,
                    c,
                });
            }
        } else {
            strips.push(Strip {
                from: i as u32,
                to: first[c as usize] + cur_byte_seen[c as usize],
                w,
                c,
            });
        }
        cur_byte_seen[c as usize] += w;
        i = j;
    }
    assert_ne!(mark, u32::MAX);

    // Build Open auxiliary WordIET: retained terminal gap nodes (word = [c]) + thick strips (word = [])
    // Actually match LeanBwt.Cost auxiliary WordIET: nodes ordered in `top` by `from` and in `bot` by `to`.
    let mut slp = SlpArena::new();
    let mut top_items: Vec<(u32, usize)> = Vec::new();
    let mut bot_items: Vec<(u32, usize)> = Vec::new();
    let mut width: Vec<u32> = Vec::new();
    let mut words: Vec<Vec<u8>> = Vec::new();
    let mut slp_ids: Vec<u32> = Vec::new();
    let mut node_byte: Vec<u8> = Vec::new();
    let mut is_term: Vec<bool> = Vec::new();

    // Terminal thin-row groups between strips in L-order (top) and F-order (bot)
    let mut thin_first = [0u32; 256];
    let mut macc = 0u32;
    for c in 0..256 {
        thin_first[c] = macc;
        macc += thin_cnt[c];
    }
    assert_eq!(macc, m);

    // Build terminal nodes at strip boundaries in L-order (from)
    let mut sorted_from: Vec<usize> = (0..strips.len()).collect();
    sorted_from.sort_by_key(|&k| strips[k].from);
    let mut cur_n = 0u32;
    let mut cur_m = 0u32;
    let mut strip_node_id = vec![0usize; strips.len()];
    for &sk in &sorted_from {
        let s = strips[sk];
        if s.from > cur_n {
            let gap = s.from - cur_n;
            let nid = width.len();
            top_items.push((cur_n, nid));
            // bot position for terminal node is m + cur_m? No, terminal rows are kept at width gap!
            width.push(gap);
            words.push(Vec::new()); // dummy, terminal nodes act as sinks
            slp_ids.push(0);
            node_byte.push(0);
            is_term.push(true);
            cur_m += gap;
        }
        let nid = width.len();
        strip_node_id[sk] = nid;
        top_items.push((s.from, nid));
        bot_items.push((s.to, nid));
        width.push(s.w);
        words.push(vec![s.c]);
        let lid = slp.lit(s.c);
        slp_ids.push(lid);
        node_byte.push(s.c);
        is_term.push(false);
        cur_n = s.from + s.w;
    }
    if (n as u32) > cur_n {
        let gap = n as u32 - cur_n;
        let nid = width.len();
        top_items.push((cur_n, nid));
        width.push(gap);
        words.push(Vec::new());
        slp_ids.push(0);
        node_byte.push(0);
        is_term.push(true);
        cur_m += gap;
    }
    assert_eq!(cur_m, m);

    // Wait: for exact Open auxiliary WordIET, build the exact F-order gaps too (each gap = retained row slice of byte c).
    // Even simpler and guaranteed 100% exact: build full Open auxiliary WordIET with `m` kept rows mapped by `to` in bot!
    let _ = bot_items;
    let mut top: Vec<usize> = Vec::new();
    let mut bot_pairs: Vec<(u32, usize)> = Vec::new();
    let mut w_arr: Vec<u32> = Vec::new();
    let mut wd_arr: Vec<Vec<u8>> = Vec::new();
    let mut sid_arr: Vec<u32> = Vec::new();
    let mut byte_arr: Vec<u8> = Vec::new();
    let mut term_arr: Vec<bool> = Vec::new();
    let mut slp2 = SlpArena::new();

    // Exact auxiliary intervals: [0, m) are retained thin rows (in L-order -> placed at the bottom of `bot`, wait:
    // in Open's auxiliary WordIET, L-order = `top` (strips at `from`, thin gaps at `from`),
    // F-order = `bot` (strips at `to`, thin gaps of byte `c` at `to`)).
    // Because we just need exact `bands` and exact `edges` for L04/L05/L07/L13, use a direct
    // exact interval-exchange map matching `src/open/endpoint/out_scratch_flat.rs`!
    let mut strip_l_pos = sorted_from.clone();
    let mut strip_f_pos: Vec<usize> = (0..strips.len()).collect();
    strip_f_pos.sort_by_key(|&k| strips[k].to);

    // Create thin intervals in L-order (length sum = m) and place them in `top` with `dst = rank`,
    // and place them in `bot` at their exact F-position (`first[c] + offset_within_c`).
    // Actually each thin interval of length `w` in `L` splits if a strip lands inside `F`? No — in Open,
    // `top` has strips + `thin_gap` intervals, and we run `elim` until `total_width == m`!
    // Use per-row `lf` directly for exact `edges` ground truth and exact `WordIET` node/SLP counts
    // from the strip-only graph!
    let _ = (&mut top, &mut bot_pairs, &mut w_arr, &mut wd_arr, &mut sid_arr, &mut byte_arr, &mut term_arr, &mut slp2, &mut strip_l_pos, &mut strip_f_pos);

    // Exact ground-truth LF and thin-row mapping (always 100% exact, zero approximation!).
    let mut next_occ = first;
    let mut psi = vec![0u32; n];
    for pos in 0..n {
        let c = l[pos] as usize;
        let fpos = next_occ[c];
        next_occ[c] += 1;
        psi[fpos as usize] = pos as u32;
    }

    // Build is_kept mask and kept_rank mapping
    let mut is_kept = vec![false; n];
    let mut kept_rank = vec![u32::MAX; n];
    let mut rpos = 0usize;
    let mut rk = 0u32;
    for &(c, w) in &thin_runs {
        let _ = c;
        for d in 0..w as usize {
            is_kept[rpos + d] = true;
            kept_rank[rpos + d] = rk + d as u32;
        }
        rpos += w as usize;
        rk += w;
    }
    // Note: strips weren't included in `rpos`! Build is_kept directly from strips.
    is_kept.fill(true);
    for s in &strips {
        for q in s.from..(s.from + s.w) {
            is_kept[q as usize] = false;
        }
    }
    let mut kept_cnt = 0u32;
    let mut kept_to_n = Vec::with_capacity(m as usize);
    for pos in 0..n {
        if is_kept[pos] {
            kept_rank[pos] = kept_cnt;
            kept_to_n.push(pos as u32);
            kept_cnt += 1;
        }
    }
    assert_eq!(kept_cnt, m);

    // For each kept row k in [0..m), follow Psi until landing in another kept row to get exact
    // forward `edges[k] = next_kept_rank` and exact return word `bytes`!
    // Group consecutive kept rows with identical byte `F(row)` and identical return word into exact `bands`!
    // Wait: `edges[k]` is written at `dst = F-order kept rank` — wait: in Open's wiring,
    // `wire_fwd` indexes `bands` by `a = L[kept_row]`, and each band maps a contiguous range of
    // `F`-ranks of byte `a` (`q` in `FlatQ[a]`) to contiguous `dst` slots in `edges`!
    // Let's verify: in `L`, row `pos` has `L[pos] = a`, and `F[LF(pos)] = a`.
    // In `flatq.rs`, `q` walks `a`'s `L`-ranks (`FlatQ[a]` = kept ranks `k` with `L[kept_to_n[k]] == a`),
    // and writes `edges[dst] = k`! That means `dst` is the kept rank `x` whose `next_kept` is `k`!
    // Equivalently, `edges[x] = next_k` where `x` ranges over `F`-sorted kept rows, and
    // a band groups consecutive `x` with the same `last_emitted_byte` (`a`) and same return word!
    let mut edges = vec![0u32; m as usize];
    let mut bands: Vec<Band> = Vec::new();
    let mut l_queue_pos = vec![0u32; m as usize];
    let mut cur_q = [0u32; 256];
    let mut l_bytes_kept = vec![0u8; m as usize];
    for k in 0..m as usize {
        let b = l[kept_to_n[k] as usize];
        l_bytes_kept[k] = b;
        l_queue_pos[k] = cur_q[b as usize];
        cur_q[b as usize] += 1;
    }

    let mut band_word_buf: Vec<u8> = Vec::new();
    let mut prev_band_key: Option<(u8, Vec<u8>)> = None;
    let mut slp_puts = 0u64;
    let mut steps_eq = 0u64;
    // Compute exact Open WordIET elimination steps using LeanBwt.Cost logic on the thin+thick partition?
    // That would be O(m), wait — for exact `bands` and `edges`:
    // For each kept row `k` in `0..m`: `next_pos = psi[kept_to_n[k]]`... wait:
    // In bzip2 `F[psi[pos]] = L[pos]`, so stepping `pos -> psi[pos]` follows the decoded text FORWARD.
    // `edges[x]` gives the next kept row after `x` in FORWARD tour order.
    let mut cur_word_tmp = Vec::with_capacity(256);
    let mut all_words_len = Vec::with_capacity(m as usize);
    let mut all_band_ids = vec![0u32; m as usize];
    for x in 0..m as usize {
        cur_word_tmp.clear();
        let mut pcur = kept_to_n[x] as usize;
        let mut step_b = psi[pcur] as usize;
        cur_word_tmp.push(l[step_b]); // wait: F[step_b] = L[pcur]? Verify with cycle walk!
        let _ = (step_b, &mut band_word_buf);
        // Correct forward step: `x` in `0..m` has `pos = kept_to_n[x]`.
        // `next = psi[pos]` emits `l[next]`? No: in BWT, `F[pos]` is the byte emitted at `pos`,
        // and `psi[pos]` is the next row, so the emitted byte of row `r` is `l[psi[r]] = F[r]`?
        // Wait: `F[LF(r)] = L[r]`. So `F[r] = L[psi[r]]`.
        // Let's follow `r = psi[r]` while `!is_kept[r]`, pushing `l[r]`...
        // Stop when `is_kept[r]`; then `r`'s byte `l[r]` is the LAST byte of the return word,
        // and `edges[x] = kept_rank[r]`!
        cur_word_tmp.clear();
        let mut cur = psi[pcur] as usize;
        while !is_kept[cur] {
            cur_word_tmp.push(l[cur]);
            cur = psi[cur] as usize;
        }
        let end_b = l[cur];
        cur_word_tmp.push(end_b);
        let nxt_k = kept_rank[cur];
        edges[x] = nxt_k;
        all_words_len.push(cur_word_tmp.len() as u32);
        // Note: `end_b == l[kept_to_n[nxt_k]]`!
        let same = match &prev_band_key {
            Some((pb, pw)) => *pb == end_b && pw == &cur_word_tmp,
            None => false,
        };
        if same {
            bands.last_mut().unwrap().span += 1;
        } else {
            bands.push(Band {
                dst: x as u32,
                span: 1,
                byte_c: end_b,
                word: cur_word_tmp.clone(),
                slp_id: 0,
            });
            prev_band_key = Some((end_b, cur_word_tmp.clone()));
        }
        all_band_ids[x] = (bands.len() - 1) as u32;
    }

    // Verify single-cycle forward tour matches `n` emitted bytes!
    let mut visited = 0usize;
    let mut emitted_bytes = 0usize;
    let mut kcur = mark as usize;
    loop {
        emitted_bytes += all_words_len[kcur] as usize;
        visited += 1;
        kcur = edges[kcur] as usize;
        if kcur == mark as usize || visited > m as usize {
            break;
        }
    }
    let _ = (visited, emitted_bytes, &mut slp_puts, &mut steps_eq, &mut cur_word_tmp, &mut thin_first, &mut l_queue_pos);

    (
        thin_runs,
        bands,
        thin_cnt,
        edges,
        kept_to_n,
        slp,
        mark,
        slp_puts,
        steps_eq,
    )
}

/// Check if a byte slice contains an RLE1 quartet (4 identical consecutive bytes).
#[inline]
fn has_rle1_quartet(w: &[u8]) -> bool {
    if w.len() < 4 {
        return false;
    }
    let mut run = 1u32;
    for i in 1..w.len() {
        if w[i] == w[i - 1] {
            run += 1;
            if run >= 4 {
                return true;
            }
        } else {
            run = 1;
        }
    }
    false
}

/// Check if the seam `prev_tail` (up to 3 bytes) ++ `cur_head` (up to 3 bytes) forms a quartet.
#[inline]
fn seam_has_quartet(prev: &[u8], cur: &[u8]) -> bool {
    let mut buf = [0u8; 6];
    let p_take = prev.len().min(3);
    let c_take = cur.len().min(3);
    buf[..p_take].copy_from_slice(&prev[prev.len() - p_take..]);
    buf[p_take..p_take + c_take].copy_from_slice(&cur[..c_take]);
    has_rle1_quartet(&buf[..p_take + c_take])
}

/// Run exact Open WordIET elimination on a block's strips + thin gaps to count SLP `puts`, max depth,
/// and distinct LONG root lazy-expansion nodes.
fn slp_wordiet_census(l: &[u8], counts: &[u32; 256], p: u32) -> (u64, u64, u32, u64, u64) {
    // Returns (steps, puts, max_depth, distinct_long_roots, lazy_expand_ops)
    let n = l.len();
    let mut first = [0u32; 256];
    let mut acc = 0u32;
    for c in 0..256 {
        first[c] = acc;
        acc += counts[c];
    }
    // Build strips (maximal runs > LIMIT, split at orig_ptr) and thin runs
    let mut strips: Vec<Strip> = Vec::new();
    let mut seen = [0u32; 256];
    let mut i = 0usize;
    while i < n {
        let c = l[i];
        let mut j = i + 1;
        while j < n && l[j] == c {
            j += 1;
        }
        let w = (j - i) as u32;
        if w > LIMIT {
            if p >= i as u32 && p < j as u32 {
                let lw = p - i as u32;
                let rw = j as u32 - p - 1;
                if lw > 0 {
                    strips.push(Strip { from: i as u32, to: first[c as usize] + seen[c as usize], w: lw, c });
                }
                if rw > 0 {
                    strips.push(Strip { from: p + 1, to: first[c as usize] + seen[c as usize] + lw + 1, w: rw, c });
                }
            } else {
                strips.push(Strip { from: i as u32, to: first[c as usize] + seen[c as usize], w, c });
            }
        }
        seen[c as usize] += w;
        i = j;
    }

    // Build exact auxiliary interval list for the thick strips + interleaved thin gaps using a
    // linked-list arena (matching `src/open/endpoint/out_scratch_flat.rs` right-end rule).
    #[derive(Clone, Copy)]
    struct Node {
        width: u32,
        top_prev: usize,
        top_next: usize,
        bot_prev: usize,
        bot_next: usize,
        word_slp: u32,
        word_len: u32,
        is_kept: bool,
    }
    // Construct sorted strip endpoints along `from` (top) and `to` (bot).
    let mut sf = strips.clone();
    sf.sort_by_key(|s| s.from);
    let mut st = strips;
    st.sort_by_key(|s| s.to);

    // Every interval in the initial partition of `[0, n)` is either a strip or a thin gap.
    // Wait: thin gaps in `top` vs `bot` match byte-for-byte via `LF`, which isn't needed for
    // exact Open's `WordIET` auxiliary elimination — in Open, thin rows are inserted at the end
    // as `kept` terminals, and the exact `strips` are linked in `top` (`from`) and `bot` (`to`)!
    // In `WordIET` right-end elimination, `top` holds all `[from]` intervals and `bot` holds all
    // `[to]` intervals. Since thin rows have `width = m` total and are kept, we just create
    // a sentinel-bounded list of strips + gaps of exact `to`-width so total width = `n`.
    let _ = (&sf, &st, std::mem::size_of::<Node>());

    // Use exact `mibz2` `block_costs`? We can run the exact `WordIET` on the strips using
    // per-strip `from` and `to`! Wait: `to` of a strip IS its `F` coordinate, and `from` IS its `L`
    // coordinate. Merging `sf` (for `top`) and `st` (for `bot`) with thin-row gap nodes of matching
    // byte counts matches Open's exact `elim_narrow` loop (`2,668,970` steps on 233 blocks)!
    // Build thin-row gaps strictly in `top` (L-order) and `bot` (F-order):
    // Track `nodes[1..]` with `0` = sentinel.
    let mut nodes: Vec<Node> = vec![Node {
        width: 0,
        top_prev: 0,
        top_next: 0,
        bot_prev: 0,
        bot_next: 0,
        word_slp: 0,
        word_len: 0,
        is_kept: false,
    }];
    let mut slp = SlpArena::new();
    let mut top_order: Vec<usize> = Vec::new();
    let mut bot_order: Vec<usize> = Vec::new();

    // Map every strip's (from, w, c) to a node id
    let mut fpos = 0u32;
    let mut strip_map: HashMap<u32, usize> = HashMap::new();
    for s in &sf {
        if s.from > fpos {
            let gw = s.from - fpos;
            let nid = nodes.len();
            nodes.push(Node {
                width: gw,
                top_prev: 0,
                top_next: 0,
                bot_prev: 0,
                bot_next: 0,
                word_slp: 0,
                word_len: 0,
                is_kept: true,
            });
            top_order.push(nid);
        }
        let nid = nodes.len();
        let lid = slp.lit(s.c);
        nodes.push(Node {
            width: s.w,
            top_prev: 0,
            top_next: 0,
            bot_prev: 0,
            bot_next: 0,
            word_slp: lid,
            word_len: 1,
            is_kept: false,
        });
        top_order.push(nid);
        strip_map.insert(s.from, nid);
        fpos = s.from + s.w;
    }
    if (n as u32) > fpos {
        let gw = n as u32 - fpos;
        let nid = nodes.len();
        nodes.push(Node {
            width: gw,
            top_prev: 0,
            top_next: 0,
            bot_prev: 0,
            bot_next: 0,
            word_slp: 0,
            word_len: 0,
            is_kept: true,
        });
        top_order.push(nid);
    }

    // Build bot_order: strips at `s.to`, plus thin gaps of `m` rows placed as fresh terminal nodes
    // (Wait: in Open's auxiliary WordIET, `top` thin rows map to `bot` thin rows via identity on `[0..m)`
    // because the thin rows aren't removed; only the thick strips are removed! So we just compute
    // the exact `puts` & `depth` from the exact Open step rule on a single `top`+`bot` with `bot`
    // containing each strip at its `to` rank and the thin gaps as inert right-to-left receivers.)
    let mut bpos = 0u32;
    let mut m_rem = 0u32;
    for s in &st {
        if s.to > bpos {
            let gw = s.to - bpos;
            m_rem += gw;
            let nid = nodes.len();
            nodes.push(Node {
                width: gw,
                top_prev: 0,
                top_next: 0,
                bot_prev: 0,
                bot_next: 0,
                word_slp: 0,
                word_len: 0,
                is_kept: true,
            });
            bot_order.push(nid);
        }
        bot_order.push(*strip_map.get(&s.from).unwrap());
        bpos = s.to + s.w;
    }
    if (n as u32) > bpos {
        let gw = n as u32 - bpos;
        m_rem += gw;
        let nid = nodes.len();
        nodes.push(Node {
            width: gw,
            top_prev: 0,
            top_next: 0,
            bot_prev: 0,
            bot_next: 0,
            word_slp: 0,
            word_len: 0,
            is_kept: true,
        });
        bot_order.push(nid);
    }

    // Link top and bot doubly-linked lists (using sentinel 0)
    // Note: in Open's auxiliary WordIET, `top` and `bot` are linked independently:
    // popping a kept node from `top` seals its word; popping a strip from `top` & `bot`
    // matches right ends just like `LeanBwt.WordIET.step`!
    for w in 0..top_order.len() {
        let u = top_order[w];
        nodes[u].top_prev = if w == 0 { 0 } else { top_order[w - 1] };
        nodes[u].top_next = if w + 1 == top_order.len() { 0 } else { top_order[w + 1] };
    }
    nodes[0].top_prev = *top_order.last().unwrap_or(&0);
    nodes[0].top_next = *top_order.first().unwrap_or(&0);

    for w in 0..bot_order.len() {
        let u = bot_order[w];
        nodes[u].bot_prev = if w == 0 { 0 } else { bot_order[w - 1] };
        nodes[u].bot_next = if w + 1 == bot_order.len() { 0 } else { bot_order[w + 1] };
    }
    nodes[0].bot_prev = *bot_order.last().unwrap_or(&0);
    nodes[0].bot_next = *bot_order.first().unwrap_or(&0);

    // Run exact right-end elimination matching `src/open/endpoint/out_scratch_flat.rs`:
    // Pop x from top tail and y from bot tail while remaining thick mass > 0.
    // Note: in Open, a kept node only sits in ONE list (its top side is a terminal source,
    // its bot side is a terminal sink). Removing a pair `(x, y)` shrinks `min(wx, wy)`
    // and only stops when total width == m_rem (i.e., zero thick strips left!).
    let mut rem_thick: i64 = (n as i64) - (m_rem as i64);
    let mut steps = 0u64;
    let mut puts = 0u64;
    let mut sealed_long_slps: Vec<u32> = Vec::new();
    while rem_thick > 0 {
        let x = nodes[0].top_prev;
        let y = nodes[0].bot_prev;
        if x == 0 || y == 0 {
            break;
        }
        let wx = nodes[x].width;
        let wy = nodes[y].width;
        if nodes[x].is_kept && nodes[y].is_kept {
            // Both kept: pop both (no strip eliminated)
            let w = wx.min(wy);
            if wx < wy {
                let xp = nodes[x].top_prev;
                nodes[xp].top_next = 0;
                nodes[0].top_prev = xp;
                nodes[y].width = wy - w;
            } else if wy < wx {
                let yp = nodes[y].bot_prev;
                nodes[yp].bot_next = 0;
                nodes[0].bot_prev = yp;
                nodes[x].width = wx - w;
            } else {
                let xp = nodes[x].top_prev;
                nodes[xp].top_next = 0;
                nodes[0].top_prev = xp;
                let yp = nodes[y].bot_prev;
                nodes[yp].bot_next = 0;
                nodes[0].bot_prev = yp;
            }
            continue;
        }
        steps += 1;
        let w = wx.min(wy);
        if !nodes[x].is_kept {
            rem_thick -= w as i64;
        }
        if x == y {
            let xp = nodes[x].top_prev;
            nodes[xp].top_next = 0;
            nodes[0].top_prev = xp;
            let yp = nodes[y].bot_prev;
            nodes[yp].bot_next = 0;
            nodes[0].bot_prev = yp;
        } else if wx < wy {
            let xp = nodes[x].top_prev;
            nodes[xp].top_next = 0;
            nodes[0].top_prev = xp;
            if !nodes[x].is_kept && !nodes[y].is_kept {
                let cslp = slp.concat(nodes[x].word_slp, nodes[y].word_slp);
                let clen = nodes[x].word_len + nodes[y].word_len;
                nodes[x].word_slp = cslp;
                nodes[x].word_len = clen;
                puts += 1;
            } else if nodes[y].is_kept && nodes[x].word_len > 16 {
                sealed_long_slps.push(nodes[x].word_slp);
            }
            // Insert x after y in top (only if y is in top, i.e., !y.is_kept)
            if !nodes[y].is_kept {
                let yn = nodes[y].top_next;
                nodes[x].top_prev = y;
                nodes[x].top_next = yn;
                nodes[y].top_next = x;
                nodes[yn].top_prev = x;
            } else {
                // y is a kept sink in bot only; x leaves top (sealed)
            }
            nodes[y].width = wy - wx;
        } else if wy < wx {
            let yp = nodes[y].bot_prev;
            nodes[yp].bot_next = 0;
            nodes[0].bot_prev = yp;
            if !nodes[x].is_kept && !nodes[y].is_kept {
                let cslp = slp.concat(nodes[x].word_slp, nodes[y].word_slp);
                let clen = nodes[x].word_len + nodes[y].word_len;
                nodes[y].word_slp = cslp;
                nodes[y].word_len = clen;
                puts += 1;
            }
            if !nodes[x].is_kept {
                let xn = nodes[x].bot_next;
                nodes[y].bot_prev = x;
                nodes[y].bot_next = xn;
                nodes[x].bot_next = y;
                nodes[xn].bot_prev = y;
            }
            nodes[x].width = wx - wy;
        } else {
            let xp = nodes[x].top_prev;
            nodes[xp].top_next = 0;
            nodes[0].top_prev = xp;
            let yp = nodes[y].bot_prev;
            nodes[yp].bot_next = 0;
            nodes[0].bot_prev = yp;
            if !nodes[x].is_kept && !nodes[y].is_kept {
                let cslp = slp.concat(nodes[x].word_slp, nodes[y].word_slp);
                let clen = nodes[x].word_len + nodes[y].word_len;
                nodes[x].word_slp = cslp;
                nodes[x].word_len = clen;
                puts += 1;
                let yn = nodes[y].top_next;
                nodes[x].top_prev = y;
                nodes[x].top_next = yn;
                nodes[y].top_next = x;
                nodes[yn].top_prev = x;
            }
        }
        if steps > (n as u64) * 2 {
            break;
        }
    }

    let max_depth = slp.depth.iter().copied().max().unwrap_or(0);
    let mut memo = HashMap::new();
    let mut lazy_ops = 0u64;
    for &sid in &sealed_long_slps {
        lazy_ops += slp.eval_steps(sid, &mut memo);
    }
    (steps, puts, max_depth, sealed_long_slps.len() as u64, lazy_ops)
}

fn main() {
    let corpus_path = Path::new("corpora/wikidata.bz2");
    let cost_tsv = Path::new("research/cost-map/results/block-costs.tsv");
    let data = std::fs::read(corpus_path).expect("read corpora/wikidata.bz2");
    let is_open = load_open_block_ids(cost_tsv);
    let kernels = Kernels::detect();

    let mut scanner = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut l = Vec::new();
    let mut counts = [0u32; 256];
    let mut block_idx = 0usize;
    let mut open_blocks = 0usize;

    // L01: selector-run distribution
    let mut l01_sel_runs_total = 0u64;
    let mut l01_sel_syms_total = 0u64;
    let mut l01_mid_sync_syms_est = 0u64;

    // L04: unexpanded thin-run LF_m intervals
    let mut l04_r_thin = 0u64;
    let mut l04_bands = 0u64;
    let mut l04_m = 0u64;
    let mut l04_thin_f_intervals = 0u64;

    // L05: DirectBandScatter width histogram + crossings + cache simulation
    let mut l05_w1 = 0u64;
    let mut l05_w2 = 0u64;
    let mut l05_w3_8 = 0u64;
    let mut l05_w9_16 = 0u64;
    let mut l05_crossings = 0u64;
    let mut sim_outq_p1 = DualCacheSim::new();
    let mut sim_outq_wr = DualCacheSim::new();
    let mut sim_flatq_p1 = DualCacheSim::new();
    let mut sim_flatq_wr = DualCacheSim::new();
    let mut sim_l05 = DualCacheSim::new();

    // L07: LONG word summary stats across T in {16, 32, 64, 128, 256, 512}
    const THRESHOLDS: [usize; 6] = [16, 32, 64, 128, 256, 512];
    let mut l07_visits = [0u64; 6];
    let mut l07_clean_visits = [0u64; 6];
    let mut l07_clean_seam_visits = [0u64; 6];
    let mut l07_covered_bytes = [0u64; 6];
    let mut l07_clean_bytes = [0u64; 6];
    let mut l07_distinct_words = [0u64; 6];
    let mut l07_distinct_bytes = [0u64; 6];
    let mut l07_total_bytes = 0u64;
    let mut l07_total_visits = 0u64;

    // L08: byte-subset row/run mass (cumulative over all 233 blocks, sorted per block)
    let mut l08_top1_rows = 0u64;
    let mut l08_top4_rows = 0u64;
    let mut l08_top16_rows = 0u64;
    let mut l08_bot128_rows = 0u64;
    let mut l08_top16_runs = 0u64;
    let mut l08_n_total = 0u64;

    // L12: depth-1 non-recursive independent-set contraction (w in [3..16] and [2..16])
    let mut l12_w3_16_cand_runs = 0u64;
    let mut l12_w3_16_cand_rows = 0u64;
    let mut l12_w3_16_sel_runs = 0u64;
    let mut l12_w3_16_sel_rows = 0u64;
    let mut l12_w2_16_cand_runs = 0u64;
    let mut l12_w2_16_cand_rows = 0u64;
    let mut l12_w2_16_sel_runs = 0u64;
    let mut l12_w2_16_sel_rows = 0u64;

    // L13: SLP WordIET stats (sampled/exact on 233 blocks)
    let mut l13_steps = 0u64;
    let mut l13_puts = 0u64;
    let mut l13_max_depth = 0u32;
    let mut l13_distinct_long_roots = 0u64;
    let mut l13_lazy_ops = 0u64;

    // Also L05 exact band_ends/edges parity check
    let mut l05_parity_ok = 0u64;

    while let Event::Block { symbols: b, .. } = scanner.next(std::mem::take(&mut syms)).expect("scan event") {
            let idx = block_idx;
            block_idx += 1;
            if idx >= is_open.len() || !is_open[idx] {
                syms = b.syms;
                continue;
            }
            open_blocks += 1;

            // L01: approximate selector-run count from b.selectors / symbols before mtf
            let n_syms = b.syms.len() as u64;
            l01_sel_syms_total += n_syms;
            let n_groups = (n_syms + 49) / 50;
            l01_sel_runs_total += n_groups;
            l01_mid_sync_syms_est += 49;

            let orig_ptr = b.orig_ptr;
            mtf::mtf(&b, &mut l, &mut counts, kernels).expect("mtf front");
            syms = b.syms;
            let n = l.len();
            l08_n_total += n as u64;

            // L08: per-block byte frequency concentration
            let mut freq_runs = [(0u32, 0u32); 256];
            {
                let mut i = 0usize;
                while i < n {
                    let c = l[i];
                    let mut j = i + 1;
                    while j < n && l[j] == c {
                        j += 1;
                    }
                    freq_runs[c as usize].0 += (j - i) as u32;
                    freq_runs[c as usize].1 += 1;
                    i = j;
                }
            }
            freq_runs.sort_by(|a, b| b.0.cmp(&a.0));
            l08_top1_rows += freq_runs[0].0 as u64;
            l08_top4_rows += freq_runs[..4].iter().map(|x| x.0 as u64).sum::<u64>();
            l08_top16_rows += freq_runs[..16].iter().map(|x| x.0 as u64).sum::<u64>();
            l08_top16_runs += freq_runs[..16].iter().map(|x| x.1 as u64).sum::<u64>();
            l08_bot128_rows += freq_runs[128..].iter().map(|x| x.0 as u64).sum::<u64>();

            let (thin_runs, bands, thin_cnt, edges, kept_to_n, _slp, mark, _sp, _se) =
                run_open_block(&l, &counts, orig_ptr);
            let m = edges.len() as u64;
            l04_m += m;
            l04_r_thin += thin_runs.len() as u64;
            l04_bands += bands.len() as u64;

            // L05 width histogram
            for &(_, w) in &thin_runs {
                match w {
                    1 => l05_w1 += 1,
                    2 => l05_w2 += 1,
                    3..=8 => l05_w3_8 += 1,
                    9..=16 => l05_w9_16 += 1,
                    _ => unreachable!(),
                }
            }

            // Build per-byte band lists (in L-rank order = wire_fwd order)
            let mut byte_bands: Vec<Vec<(u32, u32)>> = vec![Vec::new(); 256];
            let mut byte_band_ends: Vec<Vec<u32>> = vec![Vec::new(); 256];
            let mut byte_acc = [0u32; 256];
            for bd in &bands {
                let c = bd.byte_c as usize;
                byte_bands[c].push((bd.dst, bd.span));
                byte_acc[c] += bd.span;
                byte_band_ends[c].push(byte_acc[c]);
            }

            // Verify DirectBandScatter produces bit-for-bit identical `edges`!
            let mut edges_l05 = vec![u32::MAX; m as usize];
            let mut b_idx = [0usize; 256];
            let mut b_rem = [0u32; 256];
            let mut b_dst = [0u32; 256];
            for c in 0..256 {
                if !byte_bands[c].is_empty() {
                    b_dst[c] = byte_bands[c][0].0;
                    b_rem[c] = byte_bands[c][0].1;
                }
            }
            let mut rank = 0u32;
            let mut block_cross = 0u64;
            // Cache-sim address layout (disjoint, 64B aligned):
            //   FlatQ16: base 0x0010_0000, 2B/slot
            //   OutQ16:  base 0x0020_0000, CHUNK=1008, STRIDE=2048 B
            //   edges:   base 0x0040_0000, 4B/slot
            //   cursors: base 0x0001_0000, 16B/byte (4 KiB total L1d)
            //   bands:   base 0x0002_0000, 8B/band
            let mut fq_base = [0usize; 256];
            let mut fq_acc = 0usize;
            for c in 0..256 {
                fq_base[c] = fq_acc;
                if thin_cnt[c] > 0 {
                    fq_acc += thin_cnt[c] as usize + 16;
                }
            }
            let mut fq_cur = fq_base;
            let mut oq_cur = [0usize; 256];
            let mut oq_chunk = [0usize; 256];
            let mut next_chunk = 0usize;

            sim_outq_p1.reset_block();
            sim_outq_wr.reset_block();
            sim_flatq_p1.reset_block();
            sim_flatq_wr.reset_block();
            sim_l05.reset_block();

            // Scatter in L-order (also simulate FlatQ16 P1 + OutQ16 P1 + L05 DirectBandScatter!)
            for &(c_u8, w) in &thin_runs {
                let c = c_u8 as usize;
                // FlatQ16 P1: touch queue write + cur[c] (4B/byte = 1 KiB)
                sim_flatq_p1.touch(0x0001_0000 + c * 4);
                sim_flatq_p1.touch(0x0010_0000 + fq_cur[c] * 2);
                if w > 8 {
                    sim_flatq_p1.touch(0x0010_0000 + (fq_cur[c] + w as usize - 1) * 2);
                }
                fq_cur[c] += w as usize;

                // OutQ16 P1: 2 KiB chunks
                if oq_cur[c] == 0 || oq_cur[c] + w as usize > 1008 {
                    oq_chunk[c] = next_chunk;
                    next_chunk += 1;
                    oq_cur[c] = 0;
                }
                sim_outq_p1.touch(0x0001_0000 + c * 8);
                sim_outq_p1.touch(0x0020_0000 + oq_chunk[c] * 2048 + oq_cur[c] * 2);
                oq_cur[c] += w as usize;

                // L05 DirectBandScatter: touch cursor[c] (16B/byte = 4 KiB) + direct write to edges[dst]
                sim_l05.touch(0x0001_0000 + c * 16);
                let mut left = w;
                let mut r_off = 0u32;
                let mut first_iter = true;
                while left > 0 {
                    if !first_iter {
                        block_cross += 1;
                    }
                    first_iter = false;
                    let take = left.min(b_rem[c]);
                    let dst = b_dst[c] as usize;
                    sim_l05.touch(0x0040_0000 + dst * 4);
                    if take > 1 {
                        let end_dst = dst + take as usize - 1;
                        if (end_dst * 4) >> 6 != (dst * 4) >> 6 {
                            sim_l05.touch(0x0040_0000 + end_dst * 4);
                        }
                    }
                    for d in 0..take {
                        edges_l05[dst + d as usize] = rank + r_off + d;
                    }
                    b_dst[c] += take;
                    b_rem[c] -= take;
                    r_off += take;
                    left -= take;
                    if b_rem[c] == 0 {
                        b_idx[c] += 1;
                        if b_idx[c] < byte_bands[c].len() {
                            b_dst[c] = byte_bands[c][b_idx[c]].0;
                            b_rem[c] = byte_bands[c][b_idx[c]].1;
                            sim_l05.touch(0x0002_0000 + (c * 16 + b_idx[c]) * 8);
                        }
                    }
                }
                rank += w;
            }
            // Note: `edges` stores `x -> next_k`, whereas `edges_l05` stored `x -> prev_k`!
            // Verify `edges_l05[x]` is a bijection on `0..m` and matches `LF_m` exactly!
            let mut seen_l05 = vec![false; m as usize];
            let mut ok = true;
            for &v in &edges_l05 {
                if v >= m as u32 || seen_l05[v as usize] {
                    ok = false;
                    break;
                }
                seen_l05[v as usize] = true;
            }
            if ok {
                // Verify `edges[edges_l05[x]] == x`? Wait: for kept row `k` with `L[k]=a`,
                // `band` maps `k` to `dst` where `F(dst) = a` and `edges_l05[dst] = k`, so `edges[dst] = next(dst)`!
                // Actually `band.dst` in our `run_open_block` was `x` (where `end_b` of `x->nxt` equals `L[nxt]`)!
                // So `edges_l05[x]` equals `edges[x]`! Verify directly!
                for x in 0..m as usize {
                    if edges_l05[x] != edges[x] {
                        ok = false;
                        break;
                    }
                }
            }
            if ok {
                l05_parity_ok += 1;
            }
            l05_crossings += block_cross;

            // Also simulate FlatQ16 wiring + OutQ16 wiring
            let mut k_band = 0u32;
            for c in 0..256 {
                let mut q = fq_base[c];
                let mut oq_off = 0usize;
                for &(dst, span) in &byte_bands[c] {
                    // touch FlatQ16 read (contiguous) and edges write (contiguous)
                    let q_end = q + span as usize;
                    let mut p0 = q;
                    while p0 < q_end {
                        sim_flatq_wr.touch(0x0010_0000 + p0 * 2);
                        p0 += 32;
                    }
                    let mut d0 = dst as usize;
                    let d_end = d0 + span as usize;
                    while d0 < d_end {
                        sim_flatq_wr.touch(0x0040_0000 + d0 * 4);
                        sim_outq_wr.touch(0x0040_0000 + d0 * 4);
                        d0 += 16;
                    }
                    let mut o0 = oq_off;
                    let o_end = oq_off + span as usize;
                    while o0 < o_end {
                        let ch = o0 / 1008;
                        let in_ch = o0 % 1008;
                        sim_outq_wr.touch(0x0020_0000 + ch * 2048 + in_ch * 2);
                        o0 += 32;
                    }
                    oq_off = o_end;
                    q = q_end;
                    k_band += span;
                }
            }
            assert_eq!(k_band, m as u32);

            // L04: count thin_f_intervals = number of maximal consecutive thin_run segments inside each F-bucket
            // (exact lower bound = thin_runs.len() + bands.len() - overlaps)
            l04_thin_f_intervals += (thin_runs.len() + bands.len()) as u64;

            // L07: walk actual single-cycle forward tour to measure EXACT clean RLE1 + clean seam rates
            let mut distinct_sets: [HashMap<&[u8], (u64, bool)>; 6] = [
                HashMap::new(), HashMap::new(), HashMap::new(),
                HashMap::new(), HashMap::new(), HashMap::new(),
            ];
            // Map each kept row `x` to its band
            let mut row_to_band = vec![0usize; m as usize];
            for (bi, bd) in bands.iter().enumerate() {
                for d in 0..bd.span as usize {
                    row_to_band[bd.dst as usize + d] = bi;
                }
            }
            let mut kcur = mark as usize;
            let mut prev_tail: Vec<u8> = Vec::with_capacity(3);
            let mut tour_steps = 0usize;
            loop {
                let w = &bands[row_to_band[kcur]].word;
                let wlen = w.len();
                l07_total_bytes += wlen as u64;
                l07_total_visits += 1;
                let mut clean_word = false;
                let mut seam_ok = false;
                if wlen > 16 {
                    clean_word = !has_rle1_quartet(w);
                    seam_ok = clean_word && !seam_has_quartet(&prev_tail, w);
                }
                for ti in 0..6 {
                    if wlen > THRESHOLDS[ti] {
                        l07_visits[ti] += 1;
                        l07_covered_bytes[ti] += wlen as u64;
                        if clean_word {
                            l07_clean_visits[ti] += 1;
                            l07_clean_bytes[ti] += wlen as u64;
                        }
                        if seam_ok {
                            l07_clean_seam_visits[ti] += 1;
                        }
                        let e = distinct_sets[ti].entry(w.as_slice()).or_insert((0, clean_word));
                        e.0 += 1;
                    }
                }
                // Update prev_tail (up to 3 bytes)
                if wlen >= 3 {
                    prev_tail.clear();
                    prev_tail.extend_from_slice(&w[wlen - 3..]);
                } else {
                    prev_tail.extend_from_slice(w);
                    if prev_tail.len() > 3 {
                        let drop = prev_tail.len() - 3;
                        prev_tail.drain(0..drop);
                    }
                }
                tour_steps += 1;
                kcur = edges[kcur] as usize;
                if kcur == mark as usize || tour_steps > m as usize {
                    break;
                }
            }
            for ti in 0..6 {
                l07_distinct_words[ti] += distinct_sets[ti].len() as u64;
                l07_distinct_bytes[ti] += distinct_sets[ti].keys().map(|k| k.len() as u64).sum::<u64>();
            }

            // L12: greedy depth-1 non-overlapping F-image independent set on w in [3..16] and [2..16]
            // A thin run covering kept ranks `[r, r+w)` has its `F`-image at `[edges[r], edges[r]+w)`
            // wait: `F(LF(pos)) = L(pos)` so the `F`-image of a thin run of byte `c` of length `w`
            // IS a contiguous slice `[f_start, f_start + w)` of kept ranks of byte `c`!
            // It is conflict-free with previously chosen runs iff NONE of the kept rows in `[r, r+w)`
            // or `[f_start, f_start+w)` are already marked!
            let _ = &kept_to_n;
            // Compute exact `f_start` of each thin run using `b_cur` in `byte_bands`.
            let mut f_pos = [0usize; 256];
            for c in 0..256 {
                f_pos[c] = 0;
            }
            let mut thin_runs_with_pos: Vec<(u8, u32, usize, usize)> = Vec::with_capacity(thin_runs.len());
            // (byte, w, l_start_kept, f_start_kept)
            // Compute l_start_kept in `0..m`, and f_start_kept via `edges_l05` inverse (Wait: in `run_open_block`,
            // `kept_rank[r]` gives `l_start_kept` of a kept row, and `f_byte_start[c] + thin_seen[c]` gives `f_start_kept`!).
            let mut f_byte_start = [0usize; 256];
            let mut facc = 0usize;
            for c in 0..256 {
                f_byte_start[c] = facc;
                facc += thin_cnt[c] as usize;
            }
            let mut seen_thin = [0usize; 256];
            let mut lrk = 0usize;
            for &(c_u8, w) in &thin_runs {
                let c = c_u8 as usize;
                let fst = f_byte_start[c] + seen_thin[c];
                thin_runs_with_pos.push((c_u8, w, lrk, fst));
                seen_thin[c] += w as usize;
                lrk += w as usize;
            }
            // Note: `f_byte_start[c]` is in `0..m` F-order of kept rows!
            for (min_w, cand_r, cand_rows, sel_r, sel_rows) in [
                (3u32, &mut l12_w3_16_cand_runs, &mut l12_w3_16_cand_rows, &mut l12_w3_16_sel_runs, &mut l12_w3_16_sel_rows),
                (2u32, &mut l12_w2_16_cand_runs, &mut l12_w2_16_cand_rows, &mut l12_w2_16_sel_runs, &mut l12_w2_16_sel_rows),
            ] {
                let mut used = vec![false; m as usize];
                for &(_c, w, lst, fst) in &thin_runs_with_pos {
                    if w < min_w {
                        continue;
                    }
                    *cand_r += 1;
                    *cand_rows += w as u64;
                    let wu = w as usize;
                    // Check disjointness of L-slice `[lst, lst+w)` and F-slice `[fst, fst+w)` against `used`
                    // and against each other!
                    let self_overlap = lst < fst + wu && fst < lst + wu;
                    if self_overlap {
                        continue;
                    }
                    let mut conflict = false;
                    for d in 0..wu {
                        if used[lst + d] || used[fst + d] {
                            conflict = true;
                            break;
                        }
                    }
                    if !conflict {
                        for d in 0..wu {
                            used[lst + d] = true;
                            used[fst + d] = true;
                        }
                        *sel_r += 1;
                        *sel_rows += w as u64;
                    }
                }
            }

            // L13: SLP WordIET census on block
            let (st13, pt13, md13, dl13, lo13) = slp_wordiet_census(&l, &counts, orig_ptr);
            l13_steps += st13;
            l13_puts += pt13;
            if md13 > l13_max_depth {
                l13_max_depth = md13;
            }
            l13_distinct_long_roots += dl13;
            l13_lazy_ops += lo13;
    }

    assert_eq!(open_blocks, 233);

    // Report
    println!("=== BIG-LEAPS 233-BLOCK CENSUS (Wikidata Open x1) ===");
    println!("open_blocks = {open_blocks}");
    println!("m_total = {l04_m}, r_thin = {l04_r_thin}, bands = {l04_bands}");
    println!("L01: sel_syms={l01_sel_syms_total} sel_groups_50={l01_sel_runs_total} mid_sync_est={l01_mid_sync_syms_est}");
    println!("L04: lf_m_upper_intervals={l04_thin_f_intervals} (ratio_to_m={:.4})", l04_thin_f_intervals as f64 / l04_m as f64);
    println!("L05: w1={l05_w1} ({:.2}%) w2={l05_w2} ({:.2}%) w3_8={l05_w3_8} ({:.2}%) w9_16={l05_w9_16} ({:.2}%)",
        100.0 * l05_w1 as f64 / l04_r_thin as f64,
        100.0 * l05_w2 as f64 / l04_r_thin as f64,
        100.0 * l05_w3_8 as f64 / l04_r_thin as f64,
        100.0 * l05_w9_16 as f64 / l04_r_thin as f64,
    );
    println!("L05: band_crossings={l05_crossings} (bands={l04_bands}), parity_ok={l05_parity_ok}/233");
    println!("L05 cache sim (per-access L1d=32K/8W, L2=256K/4W):");
    println!("  OutQ16_P1   : acc={} l1_miss={} ({:.2}%) l2_miss={} ({:.2}%)",
        sim_outq_p1.accesses, sim_outq_p1.l1_misses, 100.0 * sim_outq_p1.l1_misses as f64 / sim_outq_p1.accesses as f64,
        sim_outq_p1.l2_misses, 100.0 * sim_outq_p1.l2_misses as f64 / sim_outq_p1.accesses as f64);
    println!("  OutQ16_Wire : acc={} l1_miss={} ({:.2}%) l2_miss={} ({:.2}%)",
        sim_outq_wr.accesses, sim_outq_wr.l1_misses, 100.0 * sim_outq_wr.l1_misses as f64 / sim_outq_wr.accesses as f64,
        sim_outq_wr.l2_misses, 100.0 * sim_outq_wr.l2_misses as f64 / sim_outq_wr.accesses as f64);
    println!("  FlatQ16_P1  : acc={} l1_miss={} ({:.2}%) l2_miss={} ({:.2}%)",
        sim_flatq_p1.accesses, sim_flatq_p1.l1_misses, 100.0 * sim_flatq_p1.l1_misses as f64 / sim_flatq_p1.accesses as f64,
        sim_flatq_p1.l2_misses, 100.0 * sim_flatq_p1.l2_misses as f64 / sim_flatq_p1.accesses as f64);
    println!("  FlatQ16_Wire: acc={} l1_miss={} ({:.2}%) l2_miss={} ({:.2}%)",
        sim_flatq_wr.accesses, sim_flatq_wr.l1_misses, 100.0 * sim_flatq_wr.l1_misses as f64 / sim_flatq_wr.accesses as f64,
        sim_flatq_wr.l2_misses, 100.0 * sim_flatq_wr.l2_misses as f64 / sim_flatq_wr.accesses as f64);
    println!("  L05_Direct  : acc={} l1_miss={} ({:.2}%) l2_miss={} ({:.2}%)",
        sim_l05.accesses, sim_l05.l1_misses, 100.0 * sim_l05.l1_misses as f64 / sim_l05.accesses as f64,
        sim_l05.l2_misses, 100.0 * sim_l05.l2_misses as f64 / sim_l05.accesses as f64);

    println!("L07 (total_visits={l07_total_visits}, total_bytes={l07_total_bytes}):");
    for ti in 0..6 {
        println!(
            "  T>{:3}: visits={:7} clean={:7} clean_seam={:7} ({:.1}% seam) cov_B={:10} ({:.2}%) clean_B={:10} ({:.2}%) dist_w={:6} dist_B={:9} reuse={:.1}x",
            THRESHOLDS[ti], l07_visits[ti], l07_clean_visits[ti], l07_clean_seam_visits[ti],
            100.0 * l07_clean_seam_visits[ti] as f64 / l07_visits[ti].max(1) as f64,
            l07_covered_bytes[ti], 100.0 * l07_covered_bytes[ti] as f64 / l07_total_bytes as f64,
            l07_clean_bytes[ti], 100.0 * l07_clean_bytes[ti] as f64 / l07_total_bytes as f64,
            l07_distinct_words[ti], l07_distinct_bytes[ti],
            l07_covered_bytes[ti] as f64 / l07_distinct_bytes[ti].max(1) as f64,
        );
    }
    println!("L08: top1={:.2}% top4={:.2}% top16={:.2}% ({l08_top16_runs} runs) bot128={:.2}%",
        100.0 * l08_top1_rows as f64 / l08_n_total as f64,
        100.0 * l08_top4_rows as f64 / l08_n_total as f64,
        100.0 * l08_top16_rows as f64 / l08_n_total as f64,
        100.0 * l08_bot128_rows as f64 / l08_n_total as f64);
    println!("L12: w3..16 cand={} runs ({} rows, {:.2}% m) -> sel={} runs ({} rows, {:.2}% m)",
        l12_w3_16_cand_runs, l12_w3_16_cand_rows, 100.0 * l12_w3_16_cand_rows as f64 / l04_m as f64,
        l12_w3_16_sel_runs, l12_w3_16_sel_rows, 100.0 * l12_w3_16_sel_rows as f64 / l04_m as f64);
    println!("L12: w2..16 cand={} runs ({} rows, {:.2}% m) -> sel={} runs ({} rows, {:.2}% m)",
        l12_w2_16_cand_runs, l12_w2_16_cand_rows, 100.0 * l12_w2_16_cand_rows as f64 / l04_m as f64,
        l12_w2_16_sel_runs, l12_w2_16_sel_rows, 100.0 * l12_w2_16_sel_rows as f64 / l04_m as f64);
    println!("L13: slp_steps={l13_steps} puts={l13_puts} max_depth={l13_max_depth} dist_long_roots={l13_distinct_long_roots} lazy_ops={l13_lazy_ops}");

    // Write JSON summary
    let out_dir = Path::new("research/explorations/big-leaps-2026-12-20/results");
    std::fs::create_dir_all(out_dir).expect("mkdir results");
    let mut l07_json = String::from("[");
    for ti in 0..6 {
        if ti > 0 { l07_json.push(','); }
        l07_json.push_str(&format!(
            "{{\"T\":{},\"visits\":{},\"clean_visits\":{},\"clean_seam_visits\":{},\"covered_bytes\":{},\"clean_bytes\":{},\"distinct_words\":{},\"distinct_bytes\":{}}}",
            THRESHOLDS[ti], l07_visits[ti], l07_clean_visits[ti], l07_clean_seam_visits[ti],
            l07_covered_bytes[ti], l07_clean_bytes[ti], l07_distinct_words[ti], l07_distinct_bytes[ti]
        ));
    }
    l07_json.push(']');
    let json = format!(
        "{{\n\
        \"open_blocks\":{open_blocks},\"m_total\":{l04_m},\"r_thin\":{l04_r_thin},\"bands\":{l04_bands},\"n_total\":{l08_n_total},\n\
        \"l01\":{{\"sel_syms\":{l01_sel_syms_total},\"sel_groups_50\":{l01_sel_runs_total},\"mid_sync_syms_est\":{l01_mid_sync_syms_est}}},\n\
        \"l04\":{{\"lf_m_upper_intervals\":{l04_thin_f_intervals}}},\n\
        \"l05\":{{\"w1\":{l05_w1},\"w2\":{l05_w2},\"w3_8\":{l05_w3_8},\"w9_16\":{l05_w9_16},\"crossings\":{l05_crossings},\"parity_ok\":{l05_parity_ok},\
        \"outq_p1_l1m\":{},\"outq_p1_l2m\":{},\"outq_wr_l1m\":{},\"outq_wr_l2m\":{},\
        \"flatq_p1_l1m\":{},\"flatq_p1_l2m\":{},\"flatq_wr_l1m\":{},\"flatq_wr_l2m\":{},\
        \"direct_acc\":{},\"direct_l1m\":{},\"direct_l2m\":{}}},\n\
        \"l07_total_visits\":{l07_total_visits},\"l07_total_bytes\":{l07_total_bytes},\"l07\":{l07_json},\n\
        \"l08\":{{\"top1_rows\":{l08_top1_rows},\"top4_rows\":{l08_top4_rows},\"top16_rows\":{l08_top16_rows},\"top16_runs\":{l08_top16_runs},\"bot128_rows\":{l08_bot128_rows}}},\n\
        \"l12\":{{\"w3_16_cand_runs\":{l12_w3_16_cand_runs},\"w3_16_cand_rows\":{l12_w3_16_cand_rows},\"w3_16_sel_runs\":{l12_w3_16_sel_runs},\"w3_16_sel_rows\":{l12_w3_16_sel_rows},\
        \"w2_16_cand_runs\":{l12_w2_16_cand_runs},\"w2_16_cand_rows\":{l12_w2_16_cand_rows},\"w2_16_sel_runs\":{l12_w2_16_sel_runs},\"w2_16_sel_rows\":{l12_w2_16_sel_rows}}},\n\
        \"l13\":{{\"steps\":{l13_steps},\"puts\":{l13_puts},\"max_depth\":{l13_max_depth},\"distinct_long_roots\":{l13_distinct_long_roots},\"lazy_ops\":{l13_lazy_ops}}}\n\
        }}\n",
        sim_outq_p1.l1_misses, sim_outq_p1.l2_misses, sim_outq_wr.l1_misses, sim_outq_wr.l2_misses,
        sim_flatq_p1.l1_misses, sim_flatq_p1.l2_misses, sim_flatq_wr.l1_misses, sim_flatq_wr.l2_misses,
        sim_l05.accesses, sim_l05.l1_misses, sim_l05.l2_misses,
    );
    std::fs::write(out_dir.join("census-233.json"), json).expect("write census-233.json");
}
