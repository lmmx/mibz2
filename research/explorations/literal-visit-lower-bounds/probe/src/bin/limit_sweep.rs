//! Exact LIMIT sweep (L in {4, 8, 12, 16, 24, 32}) and SHA-1 multiplicity histogram
//! to quantify the exact trade-off between retained visits (m, literal visits) and
//! construction work (strips, elimination proxy = strip exits) on Wikidata x1 and distinct.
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
    let limits = [4usize, 8, 12, 16, 24, 32];
    let k = Kernels::detect();
    let data = fs::read(corpus).unwrap();
    let mut bit = (0..data.len() as u64 * 8 - 48)
        .find(|&i| {
            let mut br = Bits::at(&data, i);
            (br.bits(24) as u64) << 24 | br.bits(24) as u64 == BLOCK_MAGIC
        })
        .unwrap();

    let mut ord = 0usize;
    let mut blocks = 0usize;
    let mut n_tot = 0u64;
    let mut m_by_l = [0u64; 6];
    let mut lit_by_l = [0u64; 6];
    let mut nl_by_l = [0u64; 6];
    let mut strips_by_l = [0u64; 6];
    let mut thin_runs_by_l = [0u64; 6];
    let mut long_by_l = [0u64; 6];
    // SHA-1 multiplicity buckets: [1, 2..4, 5..8, 9..16, 17..32, 33+]
    let mut sha_cnt = [0u64; 6];
    let mut sha_lits16 = [0u64; 6];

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
                    // Extract maximal runs once
                    let mut runs_vec: Vec<(usize, usize)> = Vec::new();
                    let mut i = 0;
                    while i < n {
                        let c = l[i];
                        let mut j = i + 1;
                        while j < n && l[j] == c { j += 1; }
                        runs_vec.push((i, j - i));
                        i = j;
                    }
                    let mut keep16 = vec![false; n];
                    for (li, &lim) in limits.iter().enumerate() {
                        let mut keep = vec![false; n];
                        let mut ns = 0u64;
                        let mut tr = 0u64;
                        for &(st, w) in &runs_vec {
                            if w <= lim {
                                keep[st..st + w].fill(true);
                                tr += 1;
                            } else {
                                ns += 1;
                            }
                        }
                        keep[b.orig_ptr as usize] = true;
                        let mut m = 0u64;
                        let mut lit = 0u64;
                        let mut x = b.orig_ptr as usize;
                        let mut cur_len = 0usize;
                        let mut seen_first = false;
                        let mut lng = 0u64;
                        for _ in 0..n {
                            if keep[x] {
                                if seen_first && cur_len > 16 { lng += 1; }
                                seen_first = true;
                                cur_len = 1;
                                m += 1;
                                if keep[psi[x] as usize] { lit += 1; }
                            } else {
                                cur_len += 1;
                            }
                            x = psi[x] as usize;
                        }
                        if cur_len > 16 { lng += 1; }
                        m_by_l[li] += m;
                        lit_by_l[li] += lit;
                        nl_by_l[li] += m - lit;
                        strips_by_l[li] += ns;
                        thin_runs_by_l[li] += tr;
                        long_by_l[li] += lng;
                        if lim == 16 { keep16 = keep; }
                    }
                    // SHA-1 multiplicity histogram at LIMIT=16
                    let mut is_lit16 = vec![false; n];
                    let mut x = b.orig_ptr as usize;
                    for pos in 0..n {
                        if keep16[x] && keep16[psi[x] as usize] { is_lit16[pos] = true; }
                        x = psi[x] as usize;
                    }
                    let pat = b"\"hash\":\"";
                    let mut hmap: HashMap<&[u8], (u32, u64)> = HashMap::new();
                    let mut p = 0;
                    while p + 49 <= n {
                        if &t[p..p + 8] == pat && t[p + 48] == b'"' {
                            let hs = p + 8;
                            if t[hs..hs + 40].iter().all(|&c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)) {
                                let lits = (0..40).filter(|&o| is_lit16[hs + o]).count() as u64;
                                let e = hmap.entry(&t[hs..hs + 40]).or_insert((0, 0));
                                e.0 += 1;
                                e.1 += lits;
                                p = hs + 41;
                                continue;
                            }
                        }
                        p += 1;
                    }
                    for &(c, lits) in hmap.values() {
                        let bkt = match c {
                            1 => 0,
                            2..=4 => 1,
                            5..=8 => 2,
                            9..=16 => 3,
                            17..=32 => 4,
                            _ => 5,
                        };
                        sha_cnt[bkt] += c as u64;
                        sha_lits16[bkt] += lits;
                    }
                    n_tot += n as u64;
                    blocks += 1;
                }
            }
            ord += 1;
        }
    }

    println!("=== LIMIT sweep: {label} ({blocks} blocks, n={n_tot}) ===");
    println!("{:>5} {:>11} {:>7} {:>11} {:>7} {:>9} {:>9} {:>9} {:>9}",
        "LIMIT", "m", "m/n%", "lit", "lit/m%", "nl", "strips", "thin_r", "long_w");
    for (li, &lim) in limits.iter().enumerate() {
        println!("{lim:5} {:11} {:6.2}% {:11} {:6.2}% {:9} {:9} {:9} {:9}",
            m_by_l[li], 100.0 * m_by_l[li] as f64 / n_tot as f64,
            lit_by_l[li], 100.0 * lit_by_l[li] as f64 / m_by_l[li] as f64,
            nl_by_l[li], strips_by_l[li], thin_runs_by_l[li], long_by_l[li]);
    }
    let slabels = ["1", "2..4", "5..8", "9..16", "17..32", "33+"];
    println!("SHA-1 multiplicity at LIMIT=16:");
    for i in 0..6 {
        println!("  k={:>6}: {:8} spans, {:9} lit_visits ({:.2}/40)",
            slabels[i], sha_cnt[i], sha_lits16[i], sha_lits16[i] as f64 / sha_cnt[i].max(1) as f64);
    }
}
