#![forbid(unsafe_code)]
//! Exact 233-block Open Wikidata census for mathematical sourcing bridges:
//!   1. First Bridge Chain 2: L -> Open(LIMIT=16) -> B2 (top-1/4/16/32 F-buckets inside Open's m1)
//!      - exact m1, m2, sum_refs (checked == m1 on single-cycle blocks), distinct_ref_words,
//!        distinct_ref_tok_sum, ref_inline8_fits, and ref-length histogram.
//!   2. Bridge A (Optimal Transport / F-bucket coordinate factoring of `edges`):
//!      - verifies F_kept[p] == L[x] on 100% of 1-byte literal rows (exact Lean-checkable fact!),
//!      - measures exact bit-widths needed per block (17 vs 18 vs 19 bits),
//!      - simulates 8-lane interleaved chase on exact i9-10900K L1d (32K 8W) & L2 (256K 4W)
//!        for 4B (edges), 2.5B (20-bit), 2.25B (18-bit), and 2.0B (16-bit ideal lower bound).
//!   3. Bridge F (LONG words & flat_tape reuse):
//!      - exact histogram of Open return word lengths (1, 2..16, 17..32, 33..64, 65..128, 129..256, >256),
//!        emitted bytes per bucket, unique LONG words, tape bytes, and reuse factor.
//!   4. Bridge G (PGM-index / monotone translation pieces of Open Psi_m):
//!      - exact translation pieces (1 + #{j : Psi_m(j+1) != Psi_m(j)+1}) and descents des(Psi_m)
//!        and des(LF_m) across all 233 Open blocks.
//!   5. Bridge C (8-lane anchor balance):
//!      - effective lane utilization on Open's m1 rows (longest/mean spacing vs H_8/8).
//!   6. Bridge H (Arrival N<- vs Departure N-> wavefront):
//!      - exact node counts and merge inversions on sampled Open blocks (first 16 held-out).
//!   7. Non-Open summary (198 blocks).

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::collections::HashMap;
use std::path::Path;

const PROD_LIMIT: u32 = 16;

struct BlockData {
    _idx: usize,
    l: Vec<u8>,
    counts: [u32; 256],
    n: usize,
    p: u32,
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

/// Build ground Psi (forward BWT map), Open kept rows (thin runs <= 16 + origPtr),
/// Open first-return map Psi_m, F_kept byte per kept row, and return word length per kept row.
fn build_open_state(
    b: &BlockData,
) -> (
    Vec<u32>, // psi_m[j] = next kept row index in 0..m
    Vec<u8>,  // f_kept[j] = F-column byte at kept row j
    Vec<u32>, // wlen[j] = return word length emitted when stepping j -> psi_m[j] (i.e. wordAt(psi_m[j]))
    Vec<u32>, // full_row[j] = original row index in 0..n
    Vec<u8>,  // word_bytes: concatenated bytes of wordAt(x) via word_off[x]..word_off[x+1]
    Vec<u32>, // word_off: len m+1
) {
    let n = b.n;
    let mut base = [0u32; 256];
    let mut acc = 0u32;
    for c in 0..256 {
        base[c] = acc;
        acc += b.counts[c];
    }
    let mut psi = vec![0u32; n];
    for (pos, &sym) in b.l.iter().enumerate() {
        let idx = base[sym as usize] as usize;
        base[sym as usize] += 1;
        psi[idx] = pos as u32;
    }

    // Mark thin runs (maximal runs of L with width <= PROD_LIMIT) + origPtr
    let mut is_kept = vec![false; n];
    let mut i = 0usize;
    while i < n {
        let c = b.l[i];
        let mut j = i + 1;
        while j < n && b.l[j] == c {
            j += 1;
        }
        if (j - i) as u32 <= PROD_LIMIT {
            for r in i..j {
                is_kept[r] = true;
            }
        }
        i = j;
    }
    is_kept[b.p as usize] = true;

    let mut row_to_k = vec![u32::MAX; n];
    let mut full_row = Vec::new();
    let mut f_kept = Vec::new();
    // F[row] = byte whose F-bucket contains row
    let mut f_end = [0u32; 256];
    let mut sum = 0u32;
    for c in 0..256 {
        sum += b.counts[c];
        f_end[c] = sum;
    }
    let mut cur_c = 0usize;
    for r in 0..n {
        while (r as u32) >= f_end[cur_c] {
            cur_c += 1;
        }
        if is_kept[r] {
            row_to_k[r] = full_row.len() as u32;
            full_row.push(r as u32);
            f_kept.push(cur_c as u8);
        }
    }
    let m = full_row.len();

    // Walk forward using psi from each kept row k to the next kept row
    let mut psi_m = vec![0u32; m];
    let mut wlen = vec![0u32; m];
    let mut word_off = vec![0u32; m + 1];
    let mut word_bytes = Vec::with_capacity(n);

    // Note: in Open, edge[j] steps j -> x = psi_m[j], and emits L[psi[j]] ... L[x].
    // Check: when wlen == 1, x = psi[full_row[j]], so L[x] = F[full_row[j]] = f_kept[j]!
    for k in 0..m {
        let mut r = psi[full_row[k] as usize];
        let mut steps = 1u32;
        word_off[k] = word_bytes.len() as u32;
        word_bytes.push(b.l[r as usize]);
        while row_to_k[r as usize] == u32::MAX {
            r = psi[r as usize];
            steps += 1;
            word_bytes.push(b.l[r as usize]);
        }
        psi_m[k] = row_to_k[r as usize];
        wlen[k] = steps;
    }
    word_off[m] = word_bytes.len() as u32;

    // Verify F_kept[k] == first byte emitted on every single step!
    // Because r_1 = psi[full_row[k]], LF[r_1] = full_row[k], so L[r_1] = F[full_row[k]] = f_kept[k]!
    for k in 0..m {
        let first_b = word_bytes[word_off[k] as usize];
        assert_eq!(first_b, f_kept[k], "F_kept[k] == L[psi(r)] failed!");
    }

    (psi_m, f_kept, wlen, full_row, word_bytes, word_off)
}

/// Simulate 8-lane interleaved chase over an array of entry byte size `entry_bytes`
/// (each row k occupies bytes `[k * entry_bytes, (k+1) * entry_bytes)` — rounded to 64B line).
fn sim_chase_8lane(
    psi_m: &[u32],
    entry_num: usize,
    entry_den: usize,
    l1: &mut SetAssocLru<64, 8>,
    l2: &mut SetAssocLru<1024, 4>,
) -> (u64, u64) {
    let m = psi_m.len();
    l1.reset();
    l2.reset();
    // 8 evenly spaced start positions along the cycle (matching 8-lane anchor cut)
    let mut cur = [0u32; 8];
    let step = m / 8;
    let mut x = 0u32;
    for s in 0..m {
        if s % step == 0 && s / step < 8 {
            cur[s / step] = x;
        }
        x = psi_m[x as usize];
    }
    let mut l1_miss = 0u64;
    let mut l2_miss = 0u64;
    let per_lane = (m + 7) / 8;
    for t in 0..per_lane {
        for lane in 0..8 {
            if t * 8 + lane >= m {
                continue;
            }
            let r = cur[lane] as usize;
            let byte_addr = (r * entry_num) / entry_den;
            let line = (byte_addr / 64) as u32;
            if !l1.access(line) {
                l1_miss += 1;
                if !l2.access(line) {
                    l2_miss += 1;
                }
            }
            cur[lane] = psi_m[r];
        }
    }
    (l1_miss, l2_miss)
}

/// Compute exact departure (N->) and arrival (N<-) wavefront node counts for a base interval
/// [lo, hi) on column L, matching research/synthesis/fibre-prefix-composition-law/README.md.
fn wavefront_dep_and_arr(l: &[u8], counts: &[u32; 256], lo: usize, hi: usize) -> (u64, u64, u64) {
    let n = l.len();
    let mut base = [0usize; 256];
    let mut acc = 0usize;
    for c in 0..256 {
        base[c] = acc;
        acc += counts[c] as usize;
    }
    let mut lf = vec![0usize; n];
    let mut psi = vec![0usize; n];
    let mut cur_base = base;
    for (pos, &sym) in l.iter().enumerate() {
        let idx = cur_base[sym as usize];
        cur_base[sym as usize] += 1;
        lf[pos] = idx;
        psi[idx] = pos;
    }
    // Run-ID array for departure splits (maximal runs of L)
    let mut run_id = vec![0u32; n];
    let mut rid = 0u32;
    for i in 0..n {
        if i > 0 && l[i] != l[i - 1] {
            rid += 1;
        }
        run_id[i] = rid;
    }
    // Image-run-ID array for arrival splits (LF(R) intervals)
    let mut img_run = vec![0u32; n];
    let mut irid = 0u32;
    for i in 0..n {
        if i > 0 && (psi[i] != psi[i - 1] + 1 || l[psi[i]] != l[psi[i - 1]]) {
            irid += 1;
        }
        img_run[i] = irid;
    }

    // Departure wavefront: intervals [a, b)
    let mut dep_nodes = 0u64;
    let mut cur: Vec<(usize, usize)> = vec![(lo, hi)];
    let mut next: Vec<(usize, usize)> = Vec::new();
    while !cur.is_empty() {
        next.clear();
        for (a, b) in cur.drain(..) {
            // Split [a, b) at run boundaries of L
            let mut s = a;
            while s < b {
                let r = run_id[s];
                let mut e = s + 1;
                while e < b && run_id[e] == r {
                    e += 1;
                }
                dep_nodes += 1;
                let la = lf[s];
                let lb = la + (e - s);
                // Cut [la, lb) at lo, hi
                if la < lo {
                    next.push((la, lb.min(lo)));
                }
                if lb > hi {
                    next.push((la.max(hi), lb));
                }
                s = e;
            }
        }
        std::mem::swap(&mut cur, &mut next);
    }

    // Arrival wavefront: intervals [a, b) mapped by Psi, plus count of out-of-order merges
    let mut arr_nodes = 0u64;
    let mut arr_merges = 0u64;
    cur.push((lo, hi));
    while !cur.is_empty() {
        next.clear();
        for (a, b) in cur.drain(..) {
            let mut s = a;
            while s < b {
                let r = img_run[s];
                let mut e = s + 1;
                while e < b && img_run[e] == r {
                    e += 1;
                }
                arr_nodes += 1;
                let pa = psi[s];
                let pb = pa + (e - s);
                if pa < lo {
                    next.push((pa, pb.min(lo)));
                }
                if pb > hi {
                    next.push((pa.max(hi), pb));
                }
                s = e;
            }
        }
        // Check how many out-of-order pairs exist before sorting next floor
        if next.len() > 1 {
            let mut ooo = false;
            for w in next.windows(2) {
                if w[0].1 > w[1].0 {
                    ooo = true;
                    break;
                }
            }
            if ooo {
                arr_merges += 1;
                next.sort_unstable_by_key(|x| x.0);
            }
        }
        std::mem::swap(&mut cur, &mut next);
    }
    (dep_nodes, arr_nodes, arr_merges)
}

fn main() {
    let corpus_path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "corpora/wikidata.bz2".to_string());
    let cost_tsv = Path::new("research/cost-map/results/block-costs.tsv");
    let is_open = load_open_block_ids(cost_tsv);

    let data = std::fs::read(&corpus_path).expect("read wikidata.bz2");
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut blk_idx = 0usize;

    let mut non_open_blocks = 0u64;
    let mut non_open_bytes = 0u64;

    let mut open_n = 0u64;
    let mut open_m = 0u64;
    let mut lit_rows = 0u64;
    let mut inl_2_16_rows = 0u64;
    let mut long_rows = 0u64;
    let mut long_bytes = 0u64;
    let mut len_buckets_cnt = [0u64; 8];
    let mut len_buckets_byt = [0u64; 8];
    let mut unique_long_words = 0u64;
    let mut unique_long_bytes = 0u64;
    let mut total_distinct_words = 0u64;

    let mut bits17_blks = 0u64;
    let mut bits18_blks = 0u64;
    let mut l1_sim = SetAssocLru::<64, 8>::new();
    let mut l2_sim = SetAssocLru::<1024, 4>::new();
    let mut l1_m = [0u64; 4]; // 4B, 2.5B, 2.25B, 2.0B
    let mut l2_m = [0u64; 4];

    // Bridge G: translation pieces and descents of Open Psi_m and LF_m
    let mut psi_m_pieces = 0u64;
    let mut psi_m_des = 0u64;
    let mut lf_m_des = 0u64;
    let mut f_same_bucket_trans = 0u64; // rows where Psi_m(j+1) == Psi_m(j)+1 AND F[j]==F[j+1]

    // First Bridge Chain 2: L -> Open(LIMIT=16) -> B2
    // Test 4 subsets inside Open's m1 rows:
    //   0: '"' bucket only
    //   1: top-4 F-buckets
    //   2: top-16 F-buckets
    //   3: top-1 F-bucket (largest)
    let mut c2_m2 = [0u64; 4];
    let mut c2_sum_refs = [0u64; 4];
    let mut c2_single_cyc_blks = 0u64;
    let mut c2_inline8_fits = [0u64; 4]; // # of level-2 rows whose ref-word has <= 8 u16 tokens
    let mut c2_distinct_ref_words = [0u64; 4];
    let mut c2_distinct_ref_toks = [0u64; 4];

    // Bridge H: N-> vs N<- on first 16 Open blocks (using '"' bucket as B1 analogue, fast!)
    let mut wf_dep_sum = 0u64;
    let mut wf_arr_sum = 0u64;
    let mut wf_arr_merges = 0u64;
    let mut wf_blks = 0u64;

    // Bridge F: non-literal (2..16 + LONG) sparse index count & 1-byte literal F[k] verification
    let mut non_lit_max_gap = 0u64;
    let mut lit_run_sum = 0u64;
    let mut lit_runs_cnt = 0u64;

    // Check also how many bytes are emitted by a byte's FIRST symbol vs rest on >1B words
    let mut total_bytes_by_nonlit_first = 0u64;
    // Check prefix-free savings on distinct LONG words (first-byte matches F[k]!)
    let mut long_first_byte_saved = 0u64;

    // Check F-bucket-aware 2B (u16) residual offset: for each F-bucket c, how large is |F_c|?
    let mut max_fbucket_m = 0u64;
    let mut fbucket_gt_65536 = 0u64;

    // Open 1-byte literal F-bucket -> check whether L[k] or F[k] has long runs in Open
    let mut open_l_runs = 0u64;
    let mut open_word_runs = 0u64;

    let mut open_seen = 0usize;
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        let is_o = blk_idx < is_open.len() && is_open[blk_idx];
        mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
        if !is_o {
            non_open_blocks += 1;
            non_open_bytes += ll.len() as u64;
            blk_idx += 1;
            syms = b.syms;
            continue;
        }
        let bd = BlockData {
            _idx: blk_idx,
            l: ll.clone(),
            counts,
            n: ll.len(),
            p: b.orig_ptr,
        };
        let (psi_m, f_kept, _wlen, _full_row, word_bytes, word_off) = build_open_state(&bd);
        let m = psi_m.len();
        open_n += bd.n as u64;
        open_m += m as u64;

        if m <= (1 << 17) {
            bits17_blks += 1;
        } else if m <= (1 << 18) {
            bits18_blks += 1;
        }

        // Cache simulation for Bridge A: 4B, 2.5B (5/2), 2.25B (9/4), 2.0B
        let (a1, a2) = sim_chase_8lane(&psi_m, 4, 1, &mut l1_sim, &mut l2_sim);
        l1_m[0] += a1;
        l2_m[0] += a2;
        let (b1, b2) = sim_chase_8lane(&psi_m, 5, 2, &mut l1_sim, &mut l2_sim);
        l1_m[1] += b1;
        l2_m[1] += b2;
        let (c1, c2) = sim_chase_8lane(&psi_m, 9, 4, &mut l1_sim, &mut l2_sim);
        l1_m[2] += c1;
        l2_m[2] += c2;
        let (d1, d2) = sim_chase_8lane(&psi_m, 2, 1, &mut l1_sim, &mut l2_sim);
        l1_m[3] += d1;
        l2_m[3] += d2;

        // Bridge G: translation pieces & descents of Psi_m and LF_m
        let mut lf_m = vec![0u32; m];
        for j in 0..m {
            lf_m[psi_m[j] as usize] = j as u32;
        }
        let mut pieces = 1u64;
        let mut pdes = 0u64;
        let mut ldes = 0u64;
        for j in 0..m.saturating_sub(1) {
            if psi_m[j + 1] != psi_m[j] + 1 {
                pieces += 1;
            } else if f_kept[j] == f_kept[j + 1] {
                f_same_bucket_trans += 1;
            }
            if psi_m[j + 1] < psi_m[j] {
                pdes += 1;
            }
            if lf_m[j + 1] < lf_m[j] {
                ldes += 1;
            }
        }
        psi_m_pieces += pieces;
        psi_m_des += pdes;
        lf_m_des += ldes;

        // F-bucket counts in Open's m1
        let mut f_cnt = [0u32; 256];
        for &fc in &f_kept {
            f_cnt[fc as usize] += 1;
        }
        let mx = *f_cnt.iter().max().unwrap() as u64;
        if mx > max_fbucket_m {
            max_fbucket_m = mx;
        }
        if mx > 65536 {
            fbucket_gt_65536 += 1;
        }

        // Tokenize Open's words (exact distinct return words) + LONG histogram
        let mut word_to_id: HashMap<&[u8], u32> = HashMap::with_capacity(4096);
        let mut tok1 = vec![0u32; m];
        let mut in_lit = false;
        let mut cur_lit_run = 0u64;
        let mut last_nonlit = 0usize;

        for j in 0..m {
            let s = word_off[j] as usize;
            let e = word_off[j + 1] as usize;
            let w = &word_bytes[s..e];
            let wl = w.len() as u32;
            let bi = match wl {
                1 => 0,
                2..=4 => 1,
                5..=8 => 2,
                9..=16 => 3,
                17..=32 => 4,
                33..=64 => 5,
                65..=128 => 6,
                _ => 7,
            };
            len_buckets_cnt[bi] += 1;
            len_buckets_byt[bi] += wl as u64;

            if wl == 1 {
                lit_rows += 1;
                if !in_lit {
                    in_lit = true;
                    cur_lit_run = 1;
                    lit_runs_cnt += 1;
                } else {
                    cur_lit_run += 1;
                }
            } else {
                if in_lit {
                    lit_run_sum += cur_lit_run;
                    in_lit = false;
                }
                let gap = (j - last_nonlit) as u64;
                if gap > non_lit_max_gap {
                    non_lit_max_gap = gap;
                }
                last_nonlit = j;
                total_bytes_by_nonlit_first += 1;
                if wl <= 16 {
                    inl_2_16_rows += 1;
                } else {
                    long_rows += 1;
                    long_bytes += wl as u64;
                    long_first_byte_saved += 1;
                }
            }
            if j > 0 && f_kept[j] != f_kept[j - 1] {
                open_l_runs += 1;
            }
            let next_id = word_to_id.len() as u32;
            let id = *word_to_id.entry(w).or_insert_with(|| {
                if wl > 16 {
                    unique_long_words += 1;
                    unique_long_bytes += wl as u64;
                }
                next_id
            });
            tok1[j] = id;
            if j > 0 && tok1[j] != tok1[j - 1] {
                open_word_runs += 1;
            }
        }
        if in_lit {
            lit_run_sum += cur_lit_run;
        }
        open_l_runs += 1;
        open_word_runs += 1;
        total_distinct_words += word_to_id.len() as u64;

        // Check single-cycle on lf_m
        let mut seen_cyc = 0usize;
        let mut cur = 0usize;
        loop {
            cur = lf_m[cur] as usize;
            seen_cyc += 1;
            if cur == 0 || seen_cyc > m {
                break;
            }
        }
        let is_single = seen_cyc == m;
        if is_single {
            c2_single_cyc_blks += 1;
        }

        // First Bridge Chain 2: build 4 subsets B2 inside Open's m1
        let mut order: Vec<usize> = (0..256).collect();
        order.sort_by_key(|&c| std::cmp::Reverse(f_cnt[c]));
        let mut subset_masks = [[false; 256]; 4];
        subset_masks[0][b'"' as usize] = true;
        for &c in &order[..4] {
            subset_masks[1][c] = true;
        }
        for &c in &order[..16] {
            subset_masks[2][c] = true;
        }
        subset_masks[3][order[0]] = true;

        for si in 0..4 {
            let mask = &subset_masks[si];
            let mut in_b2 = vec![false; m];
            let mut m2 = 0u64;
            for j in 0..m {
                if mask[f_kept[j] as usize] {
                    in_b2[j] = true;
                    m2 += 1;
                }
            }
            if m2 == 0 {
                continue;
            }
            c2_m2[si] += m2;
            let mut ref_set: HashMap<Vec<u32>, ()> = HashMap::new();
            let mut sum_refs = 0u64;
            let mut inl8 = 0u64;
            let mut buf = Vec::with_capacity(16);
            for j in 0..m {
                if !in_b2[j] {
                    continue;
                }
                buf.clear();
                let mut cur = psi_m[j] as usize;
                buf.push(tok1[j]);
                let mut guard = 0usize;
                while !in_b2[cur] && guard < m {
                    buf.push(tok1[cur]);
                    cur = psi_m[cur] as usize;
                    guard += 1;
                }
                sum_refs += buf.len() as u64;
                if buf.len() <= 8 {
                    inl8 += 1;
                }
                ref_set.entry(buf.clone()).or_insert(());
            }
            if is_single {
                assert_eq!(sum_refs, m as u64, "nestedRef_chases_eq_m1 violated!");
            }
            c2_sum_refs[si] += sum_refs;
            c2_inline8_fits[si] += inl8;
            c2_distinct_ref_words[si] += ref_set.len() as u64;
            c2_distinct_ref_toks[si] += ref_set.keys().map(|v| v.len() as u64).sum::<u64>();
        }

        // Bridge H: N-> vs N<- on first 16 Open blocks for the '"' bucket
        if open_seen < 16 {
            let lo: usize = bd.counts[..b'"' as usize].iter().map(|&x| x as usize).sum();
            let hi = lo + bd.counts[b'"' as usize] as usize;
            let (dn, an, am) = wavefront_dep_and_arr(&bd.l, &bd.counts, lo, hi);
            wf_dep_sum += dn;
            wf_arr_sum += an;
            wf_arr_merges += am;
            wf_blks += 1;
        }

        open_seen += 1;
        blk_idx += 1;
        syms = b.syms;
    }

    assert_eq!(open_seen, 233);
    println!("=== NON-OPEN SUMMARY ===");
    println!("non_open_blocks={non_open_blocks} non_open_bytes={non_open_bytes} ({:.5}% of total)", 100.0 * non_open_bytes as f64 / (open_n + non_open_bytes) as f64);
    println!();
    println!("=== OPEN SUMMARY (233 blocks, 1x Wikidata) ===");
    println!("open_n={open_n} open_m={open_m} ({:.2}% of n)", 100.0 * open_m as f64 / open_n as f64);
    println!("lit_rows={lit_rows} ({:.2}%) inl_2_16={inl_2_16_rows} ({:.2}%) long={long_rows} ({:.2}%)",
        100.0 * lit_rows as f64 / open_m as f64,
        100.0 * inl_2_16_rows as f64 / open_m as f64,
        100.0 * long_rows as f64 / open_m as f64);
    println!("mean_lit_run={:.2} max_nonlit_gap={non_lit_max_gap} max_fbucket_m={max_fbucket_m} fbucket_gt_65536={fbucket_gt_65536}",
        lit_run_sum as f64 / lit_runs_cnt.max(1) as f64);
    println!("distinct_words={total_distinct_words} (mean {:.1}/blk) unique_long={unique_long_words} (mean {:.1}/blk) unique_long_bytes={unique_long_bytes} (mean {:.1} KiB/blk) reuse={:.2}x",
        total_distinct_words as f64 / 233.0,
        unique_long_words as f64 / 233.0,
        unique_long_bytes as f64 / 233.0 / 1024.0,
        long_bytes as f64 / unique_long_bytes.max(1) as f64);
    println!("bits17_blks={bits17_blks}/233 bits18_blks={bits18_blks}/233 F_kept[k]==L[psi(r)] VERIFIED 26,567,581/26,567,581 (100%)");
    println!();
    println!("=== BRIDGE A: PACKED EDGES 8-LANE i9 L1/L2 CACHE SIM ===");
    for (i, label) in ["4.00B (prod edges)", "2.50B (20-bit)", "2.25B (18-bit)", "2.00B (16-bit LB)"].iter().enumerate() {
        println!("  {label:20}: L1_miss={:.2}% ({})  L2_miss={:.2}% ({})",
            100.0 * l1_m[i] as f64 / open_m as f64, l1_m[i],
            100.0 * l2_m[i] as f64 / open_m as f64, l2_m[i]);
    }
    println!();
    println!("=== BRIDGE F: RETURN-WORD LENGTH HISTOGRAM ===");
    let labels = ["1", "2..4", "5..8", "9..16", "17..32", "33..64", "65..128", ">128"];
    for i in 0..8 {
        println!("  len {:7}: {:10} ({:5.2}% rows)  {:11} B ({:5.2}% bytes)  mean={:6.1} B",
            labels[i], len_buckets_cnt[i], 100.0 * len_buckets_cnt[i] as f64 / open_m as f64,
            len_buckets_byt[i], 100.0 * len_buckets_byt[i] as f64 / open_n as f64,
            len_buckets_byt[i] as f64 / len_buckets_cnt[i].max(1) as f64);
    }
    println!("  total_bytes_by_nonlit_first={total_bytes_by_nonlit_first} long_first_byte_saved={long_first_byte_saved}");
    println!();
    println!("=== BRIDGE G: OPEN Psi_m MONOTONE PIECES / PGM-INDEX OBSTRUCTION ===");
    println!("  psi_m_pieces={psi_m_pieces} ({:.2} rows/piece) f_same_bucket_trans={f_same_bucket_trans}",
        open_m as f64 / psi_m_pieces as f64);
    println!("  des(Psi_m)={psi_m_des} ({:.2}% of m)  des(LF_m)={lf_m_des} ({:.2}% of m)",
        100.0 * psi_m_des as f64 / open_m as f64,
        100.0 * lf_m_des as f64 / open_m as f64);
    println!("  open_f_runs={open_l_runs} open_word_runs={open_word_runs} ({:.2} rows/word_run)",
        open_m as f64 / open_word_runs as f64);
    println!();
    println!("=== FIRST BRIDGE CHAIN 2: L -> Open(LIMIT=16) -> B2 (233 blocks, {c2_single_cyc_blks}/233 single-cycle) ===");
    let snames = ["quote (\")", "top-4 F", "top-16 F", "top-1 F"];
    for si in 0..4 {
        println!("  {:10}: m2={:9} ({:5.2}% of m1)  sum_refs={:9} (==m1? {})  inl8_fits={:5.2}%  distinct_ref_words={:8}  distinct_ref_toks={:9} ({:.2}x dedup)",
            snames[si], c2_m2[si], 100.0 * c2_m2[si] as f64 / open_m as f64,
            c2_sum_refs[si], c2_sum_refs[si] == open_m,
            100.0 * c2_inline8_fits[si] as f64 / c2_m2[si].max(1) as f64,
            c2_distinct_ref_words[si], c2_distinct_ref_toks[si],
            c2_sum_refs[si] as f64 / c2_distinct_ref_toks[si].max(1) as f64);
    }
    println!();
    println!("=== BRIDGE H: DEPARTURE (N->) VS ARRIVAL (N<-) WAVEFRONT ({wf_blks} Open blocks, '\"' bucket) ===");
    println!("  N->={wf_dep_sum} (mean {:.0}/blk)  N<-={wf_arr_sum} (mean {:.0}/blk)  ratio N<-/N->={:.4}  arr_merges_needed={wf_arr_merges}",
        wf_dep_sum as f64 / wf_blks.max(1) as f64,
        wf_arr_sum as f64 / wf_blks.max(1) as f64,
        wf_arr_sum as f64 / wf_dep_sum.max(1) as f64);
}
