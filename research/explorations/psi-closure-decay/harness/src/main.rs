#![forbid(unsafe_code)]
//! Exact Psi_m structure census on the 233 Open Wikidata blocks.
//! Question: does any exact structure of Psi_m (and of its closures Psi_m^2, Psi_m^4,
//! its inverse LF_m) make a representation that is cheaper to *read* than the flat links?
//! Measures, per block and in total: descents (forced at F-bucket boundaries vs unforced),
//! translation pieces, rows/piece for k = 1, 2, 4 compositions, merge-entropy bits/row,
//! distinct 64-byte lines touched by a monotone per-bucket sweep gather Psi[Psi[k]] versus
//! the row count (one line per row = no streaming gain), single-cycle check, sum of word lengths == n.

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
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


#[derive(Default, Clone, Copy)]
struct Stats {
    rows: u64,
    descents: u64,
    forced_descents: u64,
    pieces: u64,
    log2_runs_sum: f64,
}

fn perm_stats(p: &[u32], f: &[u8]) -> Stats {
    let m = p.len();
    let mut s = Stats { rows: m as u64, pieces: 1, ..Default::default() };
    for k in 0..m - 1 {
        if p[k + 1] < p[k] {
            s.descents += 1;
            if f[k] != f[k + 1] {
                s.forced_descents += 1;
            }
        }
        if p[k + 1] != p[k] + 1 {
            s.pieces += 1;
        }
    }
    s.log2_runs_sum = ((s.descents + 1) as f64).log2() * m as f64;
    s
}

fn compose(p: &[u32], q: &[u32]) -> Vec<u32> {
    // (p after q)[k] = p[q[k]]
    q.iter().map(|&x| p[x as usize]).collect()
}

fn invert(p: &[u32]) -> Vec<u32> {
    let mut r = vec![0u32; p.len()];
    for (k, &x) in p.iter().enumerate() {
        r[x as usize] = k as u32;
    }
    r
}

/// Distinct 64-byte lines (16 u32 entries) of `p` touched when gathering p[q[k]] while sweeping
/// k bucket by bucket (F-bucket runs of k). Also the same count for plain k order.
fn sweep_lines(q: &[u32], f: &[u8], nonmono_in_bucket: &mut u64) -> (u64, u64) {
    let m = q.len();
    let mut bucket_lines = 0u64;
    let mut seen: Vec<u32> = Vec::new();
    let mut lo = 0;
    while lo < m {
        let mut hi = lo + 1;
        while hi < m && f[hi] == f[lo] {
            hi += 1;
        }
        // images are increasing within a bucket: count distinct lines directly, but verify sortedness
        let mut prev_line = u32::MAX;
        let mut prev = 0u32;
        for k in lo..hi {
            if k != lo && q[k] <= prev { *nonmono_in_bucket += 1; }
            prev = q[k];
            let line = q[k] >> 4;
            if line != prev_line {
                bucket_lines += 1;
                prev_line = line;
            }
        }
        lo = hi;
    }
    seen.clear();
    let mut nat = 0u64;
    let mut prev_line = u32::MAX;
    for k in 0..m {
        let line = q[k] >> 4;
        if line != prev_line {
            nat += 1;
            prev_line = line;
        }
    }
    (bucket_lines, nat)
}

fn main() {
    let corpus_path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "corpora/wikidata.bz2".to_string());
    let cost_tsv = Path::new("research/cost-map/results/block-costs.tsv");
    let is_open = load_open_block_ids(cost_tsv);
    let data = std::fs::read(&corpus_path).expect("read corpus");
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut blk_idx = 0usize;

    let mut tot_n = 0u64;
    let mut tot_m = 0u64;
    let mut st = [Stats::default(); 5]; // psi, psi^2, psi^4, lf, lf^2
    let mut sweep_bucket = [0u64; 2]; // psi, psi (second use: gather of psi after psi)
    let mut sweep_nat = 0u64;
    let mut single_cycle = 0u64;
    let mut nonmono = 0u64;
    let mut desc_class = [0u64; 4]; // index = 2*[wlen[k]==1] + [wlen[k+1]==1]
    let mut pair_class = [0u64; 4];
    let mut open_blocks = 0u64;
    let mut sum_wlen_ok = 0u64;
    let mut max_fbucket_runs = 0u64;
    let mut psi_pieces_in_bucket_hist = [0u64; 6];

    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        let is_o = blk_idx < is_open.len() && is_open[blk_idx];
        mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
        if !is_o {
            blk_idx += 1;
            syms = b.syms;
            continue;
        }
        let bd = BlockData { _idx: blk_idx, l: ll.clone(), counts, n: ll.len(), p: b.orig_ptr };
        let (psi, f, wlen, _fr, _wb, _wo) = build_open_state(&bd);
        let m = psi.len();
        tot_n += bd.n as u64;
        tot_m += m as u64;
        open_blocks += 1;
        if wlen.iter().map(|&x| x as u64).sum::<u64>() == bd.n as u64 {
            sum_wlen_ok += 1;
        }
        // single cycle?
        let mut c = 0usize;
        let mut len = 0usize;
        loop {
            c = psi[c] as usize;
            len += 1;
            if c == 0 {
                break;
            }
        }
        if len == m {
            single_cycle += 1;
        }
        let psi2 = compose(&psi, &psi);
        let psi4 = compose(&psi2, &psi2);
        let lf = invert(&psi);
        let lf2 = compose(&lf, &lf);
        let fs = [&psi, &psi2, &psi4, &lf, &lf2];
        // F-labels for lf/lf2 domain are by position k of the *same* kept-row indexing (F-bucket of k)
        for (i, p) in fs.iter().enumerate() {
            let s = perm_stats(p, &f);
            st[i].rows += s.rows;
            st[i].descents += s.descents;
            st[i].forced_descents += s.forced_descents;
            st[i].pieces += s.pieces;
            st[i].log2_runs_sum += s.log2_runs_sum;
        }
        // exactness: a descent between k and k+1 in the same F-bucket needs a non-literal return time
        for kk in 0..m - 1 {
            if f[kk] == f[kk + 1] && psi[kk + 1] < psi[kk] {
                let l0 = wlen[kk] == 1;
                let l1 = wlen[kk + 1] == 1;
                desc_class[(l0 as usize) * 2 + l1 as usize] += 1;
            }
            if f[kk] == f[kk + 1] {
                let l0 = wlen[kk] == 1;
                let l1 = wlen[kk + 1] == 1;
                pair_class[(l0 as usize) * 2 + l1 as usize] += 1;
            }
        }
        let (bl, nat) = sweep_lines(&psi, &f, &mut nonmono);
        sweep_bucket[0] += bl;
        sweep_nat += nat;
        // buckets count
        let mut nb = 1u64;
        for kk in 1..m {
            if f[kk] != f[kk - 1] {
                nb += 1;
            }
        }
        max_fbucket_runs = max_fbucket_runs.max(nb);
        let _ = &mut psi_pieces_in_bucket_hist;
        blk_idx += 1;
        syms = b.syms;
    }

    println!("open_blocks={} sum_wlen==n_blocks={} single_cycle_blocks={}", open_blocks, sum_wlen_ok, single_cycle);
    println!("n_total={} m_total={} n/m={:.3}", tot_n, tot_m, tot_n as f64 / tot_m as f64);
    let names = ["Psi_m", "Psi_m^2", "Psi_m^4", "LF_m", "LF_m^2"];
    for i in 0..5 {
        let s = st[i];
        println!(
            "{:8} descents={:>8} ({:.3}% of m) forced={:>7} unforced={:>8} pieces={:>10} rows/piece={:.3} log2(runs)={:.2} bits/row",
            names[i], s.descents, 100.0 * s.descents as f64 / s.rows as f64, s.forced_descents,
            s.descents - s.forced_descents, s.pieces, s.rows as f64 / s.pieces as f64,
            s.log2_runs_sum / s.rows as f64
        );
    }
    println!(
        "monotone per-bucket sweep gather of Psi[Psi[k]]: distinct 64B lines of Psi touched = {} = {:.3} per row ({} lines if perfectly dense = {:.3} per row); plain k-order line changes = {} ({:.3} per row)",
        sweep_bucket[0], sweep_bucket[0] as f64 / tot_m as f64, tot_m / 16, 1.0 / 16.0, sweep_nat, sweep_nat as f64 / tot_m as f64
    );
    println!("in-bucket non-increasing adjacent pairs of Psi_m = {} ({:.3}% of m)", nonmono, 100.0*nonmono as f64/tot_m as f64);
    println!("same-bucket adjacent pairs by (lit1(k), lit1(k+1)) [00,01,10,11]: {:?}", pair_class);
    println!("same-bucket descents by the same classes                        : {:?}", desc_class);
    assert_eq!(desc_class[3], 0, "theorem: two adjacent literal rows of one F-bucket never descend");
    println!("max F-buckets per block among kept rows = {}", max_fbucket_runs);
}
