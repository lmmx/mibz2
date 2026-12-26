//! Exact content and entropy analysis of Open's literal-visit streaks (especially 33..64B)
//! on real corpora (Wikidata x1, Wikidata distinct).
use mibz2::{
    bits::Bits,
    block::{read_item, Item, BLOCK_MAGIC},
    bwt::{InverseBwt, OpenCells},
    crc, rle,
    runs::{self, Runs},
    Kernels,
};
use std::{env, fs};

fn main() {
    let a: Vec<String> = env::args().collect();
    let (corpus, step, offset) = (&a[1], a[2].parse::<usize>().unwrap(), a[3].parse::<usize>().unwrap());
    let limit_blocks: usize = a.get(4).map(|s| s.parse().unwrap()).unwrap_or(usize::MAX);
    let k = Kernels::detect();
    let data = fs::read(corpus).unwrap();
    let mut bit = (0..data.len() as u64 * 8 - 48)
        .find(|&i| {
            let mut br = Bits::at(&data, i);
            (br.bits(24) as u64) << 24 | br.bits(24) as u64 == BLOCK_MAGIC
        })
        .unwrap();

    let mut ord = 0usize;
    let mut seen_blocks = 0usize;
    let mut total_lit = 0u64;
    let mut s33_64_cnt = 0u64;
    let mut s33_64_bytes = 0u64;
    let mut s33_64_all_hex = 0u64;
    let mut s33_64_all_hex_bytes = 0u64;
    let mut s33_64_95hex = 0u64;
    let mut s33_64_95hex_bytes = 0u64;
    let mut s33_64_byte_hist = [0u64; 256];
    let mut s33_64_bg_hist = vec![0u64; 65536];
    let mut all_lit_hex_bytes = 0u64;
    let mut samples_hex = Vec::new();
    let mut samples_other = Vec::new();

    // Check literal-visit counts inside EXACT "\"hash\":\"" + 40 hex chars spans!
    let mut hash_spans = 0u64;
    let mut hash_span_bytes = 0u64;
    let mut hash_span_lit_rows = 0u64;
    let mut hash_span_nl_rows = 0u64;

    // Also measure exact literal-to-literal in-band vs cross-band transition counts (and how many
    // of those 33..64B hex streaks are in the 16 hex F-buckets!)
    let mut s33_64_len_hist = [0u64; 65];
    // For hex-streak visits: what is the target bucket count?
    let mut hex_visit_by_char = [0u64; 256];

    while bit + 48 < data.len() as u64 * 8 && seen_blocks < limit_blocks {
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

                    // Walk tour and record literal flag at each text pos
                    let mut is_lit_pos = vec![false; n];
                    let mut is_ret_pos = vec![false; n];
                    let mut x = b.orig_ptr as usize;
                    for pos in 0..n {
                        if keep[x] {
                            is_ret_pos[pos] = true;
                            if keep[psi[x] as usize] {
                                is_lit_pos[pos] = true;
                                total_lit += 1;
                                let ch = t[pos];
                                if ch.is_ascii_hexdigit() && !ch.is_ascii_uppercase() {
                                    all_lit_hex_bytes += 1;
                                }
                            }
                        }
                        x = psi[x] as usize;
                    }

                    // Extract exact literal-visit streaks
                    let mut pos = 0;
                    while pos < n {
                        if !is_lit_pos[pos] { pos += 1; continue; }
                        let st = pos;
                        while pos < n && is_lit_pos[pos] { pos += 1; }
                        let len = pos - st;
                        if (33..=64).contains(&len) {
                            let s = &t[st..pos];
                            s33_64_cnt += 1;
                            s33_64_bytes += len as u64;
                            s33_64_len_hist[len] += 1;
                            let hex_n = s.iter().filter(|&&c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)).count();
                            for &c in s { s33_64_byte_hist[c as usize] += 1; hex_visit_by_char[c as usize] += 1; }
                            for w in s.windows(2) { s33_64_bg_hist[((w[0] as usize) << 8) | w[1] as usize] += 1; }
                            if hex_n == len {
                                s33_64_all_hex += 1;
                                s33_64_all_hex_bytes += len as u64;
                                if samples_hex.len() < 5 {
                                    let pre = String::from_utf8_lossy(&t[st.saturating_sub(10)..st]).into_owned();
                                    let post = String::from_utf8_lossy(&t[pos..(pos + 6).min(n)]).into_owned();
                                    samples_hex.push(format!("len={len} ...{pre}[{}]{post}...", String::from_utf8_lossy(s)));
                                }
                            } else if hex_n * 20 >= len * 19 {
                                s33_64_95hex += 1;
                                s33_64_95hex_bytes += len as u64;
                            } else if samples_other.len() < 8 {
                                let pre = String::from_utf8_lossy(&t[st.saturating_sub(8)..st]).into_owned();
                                let post = String::from_utf8_lossy(&t[pos..(pos + 6).min(n)]).into_owned();
                                samples_other.push(format!("len={len} hex={hex_n} ...{pre}[{}]{post}...", String::from_utf8_lossy(s)));
                            }
                        }
                    }

                    // Scan for exact 40-char lowercase hex runs preceded by "\"hash\":\""
                    let pat = b"\"hash\":\"";
                    if n > 50 {
                        let mut p = 0;
                        while p + 49 <= n {
                            if &t[p..p + pat.len()] == pat {
                                let hs = p + pat.len();
                                if t[hs..hs + 40].iter().all(|&c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)) && t[hs + 40] == b'"' {
                                    hash_spans += 1;
                                    hash_span_bytes += 40;
                                    for o in 0..40 {
                                        if is_lit_pos[hs + o] {
                                            hash_span_lit_rows += 1;
                                        } else if is_ret_pos[hs + o] {
                                            hash_span_nl_rows += 1;
                                        }
                                    }
                                    p = hs + 41;
                                    continue;
                                }
                            }
                            p += 1;
                        }
                    }
                    seen_blocks += 1;
                }
            }
            ord += 1;
        }
    }

    // Compute unigram and bigram entropy of 33..64B streaks
    let h1: f64 = s33_64_byte_hist.iter().filter(|&&c| c > 0).map(|&c| {
        let p = c as f64 / s33_64_bytes as f64;
        -p * p.log2()
    }).sum();
    let tot_bg: u64 = s33_64_bg_hist.iter().sum();
    let h_pair: f64 = s33_64_bg_hist.iter().filter(|&&c| c > 0).map(|&c| {
        let p = c as f64 / tot_bg as f64;
        -p * p.log2()
    }).sum();
    let h_cond = h_pair - h1;

    println!("Corpus={corpus} blocks={seen_blocks} total_lit={total_lit}");
    println!("all_lit_lowercase_hex_bytes={all_lit_hex_bytes} ({:.2}% of all lit)", 100.0 * all_lit_hex_bytes as f64 / total_lit as f64);
    println!("33..64B streaks: cnt={s33_64_cnt} bytes={s33_64_bytes} ({:.2}% of all lit)", 100.0 * s33_64_bytes as f64 / total_lit as f64);
    println!("  100% lowercase-hex: cnt={s33_64_all_hex} ({:.2}%), bytes={s33_64_all_hex_bytes} ({:.2}% of 33..64B)", 100.0 * s33_64_all_hex as f64 / s33_64_cnt.max(1) as f64, 100.0 * s33_64_all_hex_bytes as f64 / s33_64_bytes.max(1) as f64);
    println!("  95-99% hex        : cnt={s33_64_95hex} ({:.2}%), bytes={s33_64_95hex_bytes} ({:.2}% of 33..64B)", 100.0 * s33_64_95hex as f64 / s33_64_cnt.max(1) as f64, 100.0 * s33_64_95hex_bytes as f64 / s33_64_bytes.max(1) as f64);
    println!("  entropy: H1={h1:.4} bits/B, H(c_t|c_{{t-1}})={h_cond:.4} bits/B (uniform 16-hex = 4.0000 bits/B)");
    println!("  len histogram (nonzero 33..64):");
    for len in 33..=64 {
        if s33_64_len_hist[len] > 0 {
            println!("    len={len}: {}", s33_64_len_hist[len]);
        }
    }
    println!("EXACT '\"hash\":\"<40 hex>\"' spans: {hash_spans} ({hash_span_bytes} B)");
    println!("  inside those spans: lit_visits={hash_span_lit_rows} ({:.2}/40, {:.2}% of ALL lit!), nl_ret={hash_span_nl_rows} ({:.2}/40), strip_rows={:.2}/40",
        hash_span_lit_rows as f64 / hash_spans.max(1) as f64,
        100.0 * hash_span_lit_rows as f64 / total_lit.max(1) as f64,
        hash_span_nl_rows as f64 / hash_spans.max(1) as f64,
        (hash_span_bytes - hash_span_lit_rows - hash_span_nl_rows) as f64 / hash_spans.max(1) as f64);
    println!("Samples (hex):");
    for s in &samples_hex { println!("  {s}"); }
    println!("Samples (other):");
    for s in &samples_other { println!("  {s}"); }
}
