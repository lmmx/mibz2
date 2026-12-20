#![forbid(unsafe_code)]
//! Supplementary exact 233-block measurements:
//! 1. Exact run-width histogram (w = 1..=128 and >128) for the exact greedy run-width
//!    Pareto frontier K_min(m) used in the whole-span floor derivation.
//! 2. Exact top-K (K = 63, 127, 255) return-word code coverage on Open's 233 blocks
//!    for pricing Pack3B-Top63 / split-payload links.
//! 3. Exact Psi^8 interval count & FlatQ epoch crossing census.

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::collections::HashMap;
use std::fs::File;
use std::io::Write;
use std::path::Path;

fn load_open_block_ids(cost_tsv: &Path) -> Vec<usize> {
    let text = std::fs::read_to_string(cost_tsv).expect("read block-costs.tsv");
    let mut ids = Vec::new();
    for (li, line) in text.lines().enumerate() {
        if li == 0 || line.trim().is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        if cols[1] == "1" {
            ids.push(cols[0].parse::<usize>().unwrap());
        }
    }
    ids
}

fn build_psi(l: &[u8], counts: &[u32; 256]) -> Vec<u32> {
    let n = l.len();
    let mut base = [0u32; 256];
    let mut acc = 0u32;
    for c in 0..256 {
        base[c] = acc;
        acc += counts[c];
    }
    let mut psi = vec![0u32; n];
    for (pos, &b) in l.iter().enumerate() {
        let idx = base[b as usize] as usize;
        base[b as usize] += 1;
        psi[idx] = pos as u32;
    }
    psi
}

fn count_iv(f: &[u32]) -> usize {
    if f.is_empty() {
        return 0;
    }
    let mut cnt = 1usize;
    for i in 1..f.len() {
        if f[i] != f[i - 1].wrapping_add(1) {
            cnt += 1;
        }
    }
    cnt
}

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(3)
        .expect("repo root");
    let corpus = root.join("corpora/wikidata.bz2");
    let cost_tsv = root.join("research/cost-map/results/block-costs.tsv");
    let out_dir = root.join("research/whole-span/results");

    let open_ids = load_open_block_ids(&cost_tsv);
    let data = std::fs::read(&corpus).expect("read wikidata.bz2");
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];

    // Exact run-width histogram up to 1024 + overflow list
    let mut width_counts = vec![0u64; 1025];
    let mut wide_runs: Vec<u32> = Vec::new();

    let mut total_m = 0u64;
    let mut top63_lit_only = 0u64;
    let mut top63_any_word = 0u64;
    let mut top127_any_word = 0u64;
    let mut top255_any_word = 0u64;
    let mut total_distinct_words = 0u64;
    let mut max_distinct_words = 0usize;
    let mut total_epoch_crossings = 0u64;
    let mut total_psi8_iv = 0u64;

    let mut blk_idx = 0usize;
    let mut next_want = 0usize;

    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        if next_want < open_ids.len() && blk_idx == open_ids[next_want] {
            mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
            let n = ll.len();
            let p = b.orig_ptr;

            // Maximal runs
            let mut runs: Vec<(u8, u32, u32)> = Vec::new();
            let mut i = 0usize;
            while i < n {
                let c = ll[i];
                let start = i as u32;
                i += 1;
                while i < n && ll[i] == c {
                    i += 1;
                }
                let w = i as u32 - start;
                runs.push((c, start, w));
                if (w as usize) <= 1024 {
                    width_counts[w as usize] += 1;
                } else {
                    wide_runs.push(w);
                }
            }

            // Psi^8 interval count
            let psi = build_psi(&ll, &counts);
            let psi2: Vec<u32> = psi.iter().map(|&x| psi[x as usize]).collect();
            let psi4: Vec<u32> = psi2.iter().map(|&x| psi2[x as usize]).collect();
            let psi8: Vec<u32> = psi4.iter().map(|&x| psi4[x as usize]).collect();
            total_psi8_iv += count_iv(&psi8) as u64;

            // Build retained set (LIMIT=16) and count distinct return words + top-K coverage
            let mut row_to_ret = vec![u32::MAX; n];
            let mut ret_to_row = Vec::with_capacity(n / 6);
            for &(_c, pos, w) in &runs {
                if w <= 16 {
                    for d in 0..w {
                        let r = (pos + d) as usize;
                        row_to_ret[r] = ret_to_row.len() as u32;
                        ret_to_row.push(r as u32);
                    }
                } else if pos <= p && p < pos + w {
                    let r = p as usize;
                    row_to_ret[r] = ret_to_row.len() as u32;
                    ret_to_row.push(r as u32);
                }
            }
            let m = ret_to_row.len();
            total_m += m as u64;
            total_epoch_crossings += (m / 65536) as u64;

            // Compute exact return word for each retained row (as Vec<u8> or hash)
            // Build F byte for every row:
            let mut f_byte = vec![0u8; n];
            let mut pos = 0usize;
            for c in 0..256 {
                let cnt = counts[c] as usize;
                f_byte[pos..pos + cnt].fill(c as u8);
                pos += cnt;
            }

            let mut word_freq: HashMap<u64, u64> = HashMap::new();
            let mut lit_freq = [0u64; 256];
            for &row in &ret_to_row {
                let mut cur = row;
                let mut h = 0xcbf29ce484222325u64;
                let mut wlen = 0u32;
                let first_b = f_byte[cur as usize];
                loop {
                    let ch = f_byte[cur as usize];
                    h ^= u64::from(ch);
                    h = h.wrapping_mul(0x100000001b3);
                    wlen += 1;
                    cur = psi[cur as usize];
                    if row_to_ret[cur as usize] != u32::MAX {
                        break;
                    }
                }
                if wlen == 1 {
                    lit_freq[first_b as usize] += 1;
                }
                // Mix length to avoid hash collision
                h ^= u64::from(wlen).wrapping_mul(0x9e3779b97f4a7c15);
                *word_freq.entry(h).or_insert(0) += 1;
            }
            total_distinct_words += word_freq.len() as u64;
            if word_freq.len() > max_distinct_words {
                max_distinct_words = word_freq.len();
            }

            let mut lf: Vec<u64> = lit_freq.to_vec();
            lf.sort_unstable_by(|a, b| b.cmp(a));
            top63_lit_only += lf.iter().take(63).sum::<u64>();

            let mut wf: Vec<u64> = word_freq.values().copied().collect();
            wf.sort_unstable_by(|a, b| b.cmp(a));
            top63_any_word += wf.iter().take(63).sum::<u64>();
            top127_any_word += wf.iter().take(127).sum::<u64>();
            top255_any_word += wf.iter().take(255).sum::<u64>();

            next_want += 1;
        }
        blk_idx += 1;
        syms = b.syms;
    }

    // Write run-width histogram TSV
    let mut fh = File::create(out_dir.join("run-width-hist-233.tsv")).unwrap();
    writeln!(fh, "width\truns\trows").unwrap();
    for w in 1..=1024 {
        if width_counts[w] > 0 {
            writeln!(fh, "{}\t{}\t{}", w, width_counts[w], width_counts[w] * w as u64).unwrap();
        }
    }
    let mut wide_map: HashMap<u32, u64> = HashMap::new();
    for w in wide_runs {
        *wide_map.entry(w).or_insert(0) += 1;
    }
    let mut wide_keys: Vec<u32> = wide_map.keys().copied().collect();
    wide_keys.sort_unstable();
    for w in wide_keys {
        let cnt = wide_map[&w];
        writeln!(fh, "{}\t{}\t{}", w, cnt, cnt * u64::from(w)).unwrap();
    }

    println!("=== EXTRA 233-BLOCK CENSUS ===");
    println!("Psi^8 intervals    = {} ({:.4} r, {:.4} m)", total_psi8_iv, total_psi8_iv as f64 / 15141602.0, total_psi8_iv as f64 / total_m as f64);
    println!("FlatQ epochs total = {} ({:.2} / block)", total_epoch_crossings, total_epoch_crossings as f64 / 233.0);
    println!("Distinct words/blk = mean {:.1}, max {}", total_distinct_words as f64 / 233.0, max_distinct_words);
    println!("Top-63 lit-only    = {} ({:.2}% of m)", top63_lit_only, 100.0 * top63_lit_only as f64 / total_m as f64);
    println!("Top-63 any word    = {} ({:.2}% of m, escape {:.2}%)", top63_any_word, 100.0 * top63_any_word as f64 / total_m as f64, 100.0 * (1.0 - top63_any_word as f64 / total_m as f64));
    println!("Top-127 any word   = {} ({:.2}% of m, escape {:.2}%)", top127_any_word, 100.0 * top127_any_word as f64 / total_m as f64, 100.0 * (1.0 - top127_any_word as f64 / total_m as f64));
    println!("Top-255 any word   = {} ({:.2}% of m, escape {:.2}%)", top255_any_word, 100.0 * top255_any_word as f64 / total_m as f64, 100.0 * (1.0 - top255_any_word as f64 / total_m as f64));
}
