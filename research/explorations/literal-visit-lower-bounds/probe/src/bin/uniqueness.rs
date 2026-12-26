//! Independent refutation check: quantify exact substring repetition (k = 4, 8, 12, 16)
//! inside Open's literal visits on Wikidata x1 and distinct.
//!
//! If a k-gram starting at a literal visit occurs only ONCE (or <= 16 times) in the block,
//! then NO dictionary/LZ77/grammar/copy scheme can eliminate it via repetition within the block
//! (and cross-block repetition is already ruled out: 0/1,962 code-length vectors repeat).
use mibz2::{
    bits::Bits,
    block::{read_item, Item, BLOCK_MAGIC},
    bwt::{InverseBwt, OpenCells},
    crc, rle,
    runs::{self, Runs},
    Kernels,
};
use std::{collections::HashMap, env, fs};

fn main() {
    let a: Vec<String> = env::args().collect();
    let (label, corpus, step, offset) = (&a[1], &a[2], a[3].parse::<usize>().unwrap(), a[4].parse::<usize>().unwrap());
    let k = Kernels::detect();
    let data = fs::read(corpus).unwrap();
    let mut bit = (0..data.len() as u64 * 8 - 48)
        .find(|&i| {
            let mut br = Bits::at(&data, i);
            (br.bits(24) as u64) << 24 | br.bits(24) as u64 == BLOCK_MAGIC
        })
        .unwrap();

    let mut blocks = 0usize;
    let mut total_lit = 0u64;
    let mut lit_4g_unique = 0u64;
    let mut lit_4g_le16 = 0u64;
    let mut lit_8g_unique = 0u64;
    let mut lit_8g_le16 = 0u64;
    let mut lit_4g_prev_seen = 0u64;
    let mut lit_8g_prev_seen = 0u64;
    let mut ord = 0usize;

    // Also measure exact UUID uniqueness and literal-visit share inside repeated vs unique SHA-1s
    let mut total_uuids = 0u64;
    let mut unique_uuids = 0u64;
    let mut sha1_total = 0u64;
    let mut sha1_unique = 0u64;
    let mut sha1_le16 = 0u64;
    let mut sha1_gt16 = 0u64;
    let mut lit_in_sha1_gt16 = 0u64;
    let mut lit_in_sha1_le16 = 0u64;

    while bit + 48 < data.len() as u64 * 8 {
        let mut br = Bits::at(&data, bit);
        let Ok(item) = read_item(&mut br, 9, Vec::new()) else { break };
        bit = br.bit_pos();
        let b = match item {
            Item::End(_) => {
                bit = bit.div_ceil(8) * 8 + 32;
                if bit + 48 >= data.len() as u64 * 8 { break; }
                continue;
            }
            Item::Block(b) => b,
        };
        let mut r = Runs::default();
        let n = runs::front(&b, &mut r, k).unwrap();
        if n >= 100_000 {
            if ord % step == offset {
                let mut l = Vec::with_capacity(n);
                for &rec in r.records() {
                    let (c, w) = ((rec >> 8) as u8, (rec & 0xff) as usize);
                    l.extend(std::iter::repeat(c).take(w));
                }
                let mut open = OpenCells::default();
                let mut t = Vec::new();
                if open.invert_runs(&r, n, b.orig_ptr, &mut t, k) {
                    let mut post = Vec::new();
                    rle::unrle(&t, &mut post, k).unwrap();
                    assert_eq!(crc::crc32(&post, k), b.crc);
                    let mut cnt = [0usize; 257];
                    for &c in &l { cnt[c as usize + 1] += 1; }
                    for c in 0..256 { cnt[c + 1] += cnt[c]; }
                    let mut psi = vec![0u32; n];
                    let mut next = cnt;
                    for (i, &c) in l.iter().enumerate() {
                        psi[next[c as usize]] = i as u32;
                        next[c as usize] += 1;
                    }
                    let mut keep = vec![false; n];
                    let mut i = 0;
                    while i < n {
                        let c = l[i];
                        let mut j = i + 1;
                        while j < n && l[j] == c { j += 1; }
                        if j - i <= 16 { keep[i..j].fill(true); }
                        i = j;
                    }
                    keep[b.orig_ptr as usize] = true;

                    let mut is_lit = vec![false; n];
                    let mut x = b.orig_ptr as usize;
                    for pos in 0..n {
                        if keep[x] && keep[psi[x] as usize] {
                            is_lit[pos] = true;
                            total_lit += 1;
                        }
                        x = psi[x] as usize;
                    }

                    // 4-gram and 8-gram frequency across ALL text positions (not just literal!)
                    let mut c4: HashMap<u32, u32> = HashMap::with_capacity(n / 2);
                    let mut c8: HashMap<u64, u32> = HashMap::with_capacity(n / 2);
                    if n >= 8 {
                        for p in 0..n - 4 {
                            let g = u32::from_le_bytes([t[p], t[p + 1], t[p + 2], t[p + 3]]);
                            *c4.entry(g).or_insert(0) += 1;
                        }
                        for p in 0..n - 8 {
                            let g = u64::from_le_bytes([t[p], t[p + 1], t[p + 2], t[p + 3], t[p + 4], t[p + 5], t[p + 6], t[p + 7]]);
                            *c8.entry(g).or_insert(0) += 1;
                        }
                        let mut s4 = std::collections::HashSet::with_capacity(n / 2);
                        let mut s8 = std::collections::HashSet::with_capacity(n / 2);
                        for p in 0..n - 8 {
                            let g4 = u32::from_le_bytes([t[p], t[p + 1], t[p + 2], t[p + 3]]);
                            let g8 = u64::from_le_bytes([t[p], t[p + 1], t[p + 2], t[p + 3], t[p + 4], t[p + 5], t[p + 6], t[p + 7]]);
                            let prev4 = !s4.insert(g4);
                            let prev8 = !s8.insert(g8);
                            if is_lit[p] {
                                let f4 = c4[&g4];
                                let f8 = c8[&g8];
                                if f4 == 1 { lit_4g_unique += 1; }
                                if f4 <= 16 { lit_4g_le16 += 1; }
                                if f8 == 1 { lit_8g_unique += 1; }
                                if f8 <= 16 { lit_8g_le16 += 1; }
                                if prev4 { lit_4g_prev_seen += 1; }
                                if prev8 { lit_8g_prev_seen += 1; }
                            }
                        }
                    }

                    // UUID uniqueness per block
                    let mut umap: HashMap<&[u8], u32> = HashMap::new();
                    let mut p = 0;
                    while p + 37 <= n {
                        if t[p] == b'$' && t[p + 9] == b'-' && t[p + 14] == b'-' && t[p + 19] == b'-' && t[p + 24] == b'-' {
                            *umap.entry(&t[p + 1..p + 37]).or_insert(0) += 1;
                            p += 37;
                        } else { p += 1; }
                    }
                    for &cnt in umap.values() {
                        total_uuids += cnt as u64;
                        if cnt == 1 { unique_uuids += 1; }
                    }

                    // SHA-1 uniqueness vs Open literal capture
                    let pat = b"\"hash\":\"";
                    let mut hmap: HashMap<&[u8], (u32, u64)> = HashMap::new();
                    p = 0;
                    while p + 49 <= n {
                        if &t[p..p + 8] == pat && t[p + 48] == b'"' {
                            let hs = p + 8;
                            if t[hs..hs + 40].iter().all(|&c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)) {
                                let lits = (0..40).filter(|&o| is_lit[hs + o]).count() as u64;
                                let e = hmap.entry(&t[hs..hs + 40]).or_insert((0, 0));
                                e.0 += 1;
                                e.1 += lits;
                                p = hs + 41;
                                continue;
                            }
                        }
                        p += 1;
                    }
                    for &(cnt, lits) in hmap.values() {
                        sha1_total += cnt as u64;
                        if cnt == 1 { sha1_unique += 1; }
                        if cnt <= 16 {
                            sha1_le16 += cnt as u64;
                            lit_in_sha1_le16 += lits;
                        } else {
                            sha1_gt16 += cnt as u64;
                            lit_in_sha1_gt16 += lits;
                        }
                    }

                    blocks += 1;
                }
            }
            ord += 1;
        }
    }

    println!("=== {label} ({blocks} blocks, total_lit={total_lit}) ===");
    println!("Literal 4-grams: freq==1: {:.2}%, freq<=16: {:.2}%, LZ-seen-before: {:.2}%",
        100.0 * lit_4g_unique as f64 / total_lit as f64,
        100.0 * lit_4g_le16 as f64 / total_lit as f64,
        100.0 * lit_4g_prev_seen as f64 / total_lit as f64);
    println!("Literal 8-grams: freq==1: {:.2}%, freq<=16: {:.2}%, LZ-seen-before: {:.2}%",
        100.0 * lit_8g_unique as f64 / total_lit as f64,
        100.0 * lit_8g_le16 as f64 / total_lit as f64,
        100.0 * lit_8g_prev_seen as f64 / total_lit as f64);
    println!("UUIDs: total={total_uuids}, freq==1={unique_uuids} ({:.4}%)",
        100.0 * unique_uuids as f64 / total_uuids.max(1) as f64);
    println!("SHA-1: total={sha1_total}, freq==1={sha1_unique} ({:.2}%), <=16={sha1_le16} ({:.2}%), >16={sha1_gt16} ({:.2}%)",
        100.0 * sha1_unique as f64 / sha1_total.max(1) as f64,
        100.0 * sha1_le16 as f64 / sha1_total.max(1) as f64,
        100.0 * sha1_gt16 as f64 / sha1_total.max(1) as f64);
    println!("  lits in SHA-1 <=16: {lit_in_sha1_le16} ({:.2}/40); lits in SHA-1 >16: {lit_in_sha1_gt16} ({:.2}/40)",
        lit_in_sha1_le16 as f64 / sha1_le16.max(1) as f64,
        lit_in_sha1_gt16 as f64 / sha1_gt16.max(1) as f64);
}
