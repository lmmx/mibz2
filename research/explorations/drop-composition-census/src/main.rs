#![forbid(unsafe_code)]
//! Drop-composition census on the 233 Open Wikidata blocks.
//!
//! Open's retained set R (rows in L-runs of width <= 16, plus origPtr's row) carries a
//! first-return successor psi_m[k] and return word w(k). The tour from the start row s
//! visits every row of R once. If, at the moment edges[k] is written, the target
//! t = psi_m[k] already holds its final link, k can absorb t on the spot:
//!     psi'(k) = psi'(t),  w'(k) = w(k) ++ w'(t),  t leaves the tour.
//! Because psi_m is a permutation, k is t's only predecessor, so the result is exactly
//! the first-return map and return words on R \ A (A = absorbed rows), provided s is not
//! in A (LeanBwt.subsetTour_bwt). No selection pass, no scatter.
//!
//! "Already final" depends on the order edges are written:
//!   Row  : increasing retained row k (a separate Gauss-Seidel pass after wiring; M-17's order)
//!   Wire : the order the shipped forward FlatQ16 wiring writes them. For each byte a and
//!          increasing queue position, so increasing F-row of the target's L occurrence:
//!          key(k) = LF(full_row(psi_m(k))), the last row of k's excursion.
//! Caps on accepted concatenations:
//!   L2   : literal + literal only (both current words are 1 byte) -> a 2-byte word
//!   I16  : current lengths sum to <= 16 (stays an inline word)
//!   U    : unlimited (ceiling; needs new tape words)
//! Every variant is checked byte-exact against the uncontracted tour from s, and the
//! contracted tour must close after exactly |R| - |A| steps.

mod common;
use common::*;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq)]
enum Order {
    Row,
    Wire,
}
#[derive(Clone, Copy, PartialEq)]
enum Cap {
    L2,
    I16,
    U,
}

#[derive(Default, Clone)]
struct Out {
    m: u64,
    absorbed: u64,
    eligible: u64, // rows whose target was final when written
    lit_rows: u64,
    new_words: u64, // distinct composed word contents
    new_bytes: u64, // bytes of distinct composed words (dictionary growth)
    codes: u64,     // distinct words after composition (original distinct + new)
    code_overflow: u64,
    chain_max: u64, // most original rows merged into one surviving row
    exact: u64,
    pieces: u64,
    piece_rows: [u64; 4], // absorbed rows in contiguous pieces of length 1, 2-3, 4-7, >=8
}

fn sweep(st: &State, order: Order, cap: Cap, orig_distinct: u64, bits: u32) -> Out {
    let m = st.psi_m.len();
    let mut link = st.psi_m.clone();
    let mut len: Vec<u32> = (0..m)
        .map(|k| st.word_off[k + 1] - st.word_off[k])
        .collect();
    let mut parts: Vec<Vec<u32>> = vec![Vec::new(); m]; // absorbed original rows, in order
    let mut absorbed = vec![false; m];
    let seq: Vec<u32> = match order {
        Order::Row => (0..m as u32).collect(),
        Order::Wire => {
            let mut v: Vec<u32> = (0..m as u32).collect();
            v.sort_unstable_by_key(|&k| st.key[k as usize]);
            v
        }
    };
    // pos[k] = time edges[k] is written
    let mut pos = vec![0u32; m];
    for (i, &k) in seq.iter().enumerate() {
        pos[k as usize] = i as u32;
    }
    let mut o = Out {
        m: m as u64,
        ..Default::default()
    };
    for &k in &seq {
        let k = k as usize;
        let t = link[k] as usize;
        if t == k || k == st.s as usize || t == st.s as usize || pos[t] >= pos[k] {
            continue;
        }
        o.eligible += 1;
        let ok = match cap {
            Cap::L2 => len[k] == 1 && len[t] == 1,
            Cap::I16 => len[k] + len[t] <= 16,
            Cap::U => true,
        };
        if !ok {
            continue;
        }
        link[k] = link[t];
        len[k] += len[t];
        let mut pt = std::mem::take(&mut parts[t]);
        parts[k].push(t as u32);
        parts[k].append(&mut pt);
        absorbed[t] = true;
        o.absorbed += 1;
    }
    // contiguous-piece census (only meaningful for the composing variants)
    {
        let mut run = 0u64;
        let mut prev: Option<(u32, u32)> = None;
        let flush = |run: u64, o: &mut Out| {
            if run > 0 {
                let b = match run {
                    1 => 0,
                    2..=3 => 1,
                    4..=7 => 2,
                    _ => 3,
                };
                o.piece_rows[b] += run;
                o.pieces += 1;
            }
        };
        for &k in &seq {
            let k = k as usize;
            let t = st.psi_m[k];
            let comp = !parts[k].is_empty() && parts[k][0] == t;
            if comp {
                if let Some((pk, pt)) = prev {
                    if pk + 1 == k as u32 && pt + 1 == t {
                        run += 1;
                        prev = Some((k as u32, t));
                        continue;
                    }
                }
                flush(run, &mut o);
                run = 1;
                prev = Some((k as u32, t));
            } else {
                flush(run, &mut o);
                run = 0;
                prev = None;
            }
        }
        flush(run, &mut o);
    }
    // distinct composed words and code space
    let mut set: HashSet<Vec<u8>> = HashSet::new();
    for k in 0..m {
        if absorbed[k] {
            continue;
        }
        if len[k] == 1 {
            o.lit_rows += 1;
        }
        if !parts[k].is_empty() {
            o.chain_max = o.chain_max.max(parts[k].len() as u64 + 1);
            let mut w = word(st, k).to_vec();
            for &q in &parts[k] {
                w.extend_from_slice(word(st, q as usize));
            }
            if set.insert(w.clone()) {
                o.new_bytes += w.len() as u64;
            }
        }
    }
    o.new_words = set.len() as u64;
    o.codes = orig_distinct + o.new_words;
    let code_bits = 32 - bits;
    if o.codes > (1u64 << code_bits) {
        o.code_overflow = 1;
    }
    // exactness: contracted tour from s equals uncontracted tour from s, and closes
    let mut a = Vec::with_capacity(st.word_bytes.len());
    let mut x = st.s as usize;
    for _ in 0..m {
        a.extend_from_slice(word(st, x));
        x = st.psi_m[x] as usize;
    }
    assert_eq!(x, st.s as usize, "block is not a single cycle");
    let mut bb = Vec::with_capacity(a.len());
    let mut x = st.s as usize;
    let steps = m as u64 - o.absorbed;
    for _ in 0..steps {
        assert!(!absorbed[x]);
        bb.extend_from_slice(word(st, x));
        for &q in &parts[x] {
            bb.extend_from_slice(word(st, q as usize));
        }
        x = link[x] as usize;
    }
    o.exact = (x == st.s as usize && a == bb) as u64;
    o
}

fn main() {
    let corpus = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "corpora/wikidata.bz2".into());
    let blocks = load_open_blocks(&corpus);
    let variants = [
        (Order::Row, Cap::L2, "row_L2"),
        (Order::Row, Cap::I16, "row_I16"),
        (Order::Row, Cap::U, "row_U"),
        (Order::Wire, Cap::L2, "wire_L2"),
        (Order::Wire, Cap::I16, "wire_I16"),
        (Order::Wire, Cap::U, "wire_U"),
    ];
    let threads = std::thread::available_parallelism()
        .map(|x| x.get())
        .unwrap_or(4)
        .min(4);
    let chunks: Vec<&[Block]> = blocks.chunks(blocks.len().div_ceil(threads)).collect();
    let mut rows: Vec<(usize, u64, Vec<Out>, (u64, u64))> = std::thread::scope(|s| {
        let hs: Vec<_> = chunks
            .iter()
            .map(|ch| {
                s.spawn(move || {
                    let mut r = Vec::new();
                    for b in ch.iter() {
                        let st = build(b);
                        let m = st.psi_m.len();
                        let bits = if m <= 1 << 17 { 17 } else { 18 };
                        let mut distinct: HashMap<&[u8], ()> = HashMap::new();
                        let mut lits = 0u64;
                        let mut desc = 0u64;
                        for k in 0..m {
                            distinct.insert(word(&st, k), ());
                            if st.word_off[k + 1] - st.word_off[k] == 1 {
                                lits += 1;
                            }
                            if (st.psi_m[k] as usize) < k {
                                desc += 1;
                            }
                        }
                        let od = distinct.len() as u64;
                        let outs: Vec<Out> = variants
                            .iter()
                            .map(|&(o, c, _)| sweep(&st, o, c, od, bits))
                            .collect();
                        r.push((b.id, m as u64, outs, (lits, desc)));
                    }
                    r
                })
            })
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    rows.sort_by_key(|r| r.0);
    let mut tsv = String::from("block\tm\tliterals\tdrops");
    for v in &variants {
        tsv += &format!("\t{0}_absorbed\t{0}_new_words\t{0}_codes\t{0}_exact", v.2);
    }
    tsv += "\n";
    let mut tot = vec![Out::default(); variants.len()];
    let (mut tm, mut tl, mut td) = (0u64, 0u64, 0u64);
    for (id, m, outs, (lits, desc)) in &rows {
        tm += m;
        tl += lits;
        td += desc;
        tsv += &format!("{id}\t{m}\t{lits}\t{desc}");
        for (i, o) in outs.iter().enumerate() {
            tsv += &format!(
                "\t{}\t{}\t{}\t{}",
                o.absorbed, o.new_words, o.codes, o.exact
            );
            let t = &mut tot[i];
            t.m += o.m;
            t.absorbed += o.absorbed;
            t.eligible += o.eligible;
            t.lit_rows += o.lit_rows;
            t.new_words += o.new_words;
            t.new_bytes += o.new_bytes;
            t.code_overflow += o.code_overflow;
            t.chain_max = t.chain_max.max(o.chain_max);
            t.exact += o.exact;
            t.pieces += o.pieces;
            for b in 0..4 {
                t.piece_rows[b] += o.piece_rows[b];
            }
        }
        tsv += "\n";
    }
    std::fs::create_dir_all("research/explorations/drop-composition-census/results").unwrap();
    std::fs::write(
        "research/explorations/drop-composition-census/results/per-block.tsv",
        &tsv,
    )
    .unwrap();
    println!(
        "blocks 233  m {tm}  literal rows {tl} ({:.2}%)  drops psi_m(k)<k {td} ({:.2}%)",
        100.0 * tl as f64 / tm as f64,
        100.0 * td as f64 / tm as f64
    );
    println!("variant\tabsorbed\tf=absorbed/m\teligible\tvisits_left\tliterals_left\tnew_words\tnew_bytes\tcode_overflow_blocks\tchain_max\texact_blocks");
    for (i, v) in variants.iter().enumerate() {
        let t = &tot[i];
        println!(
            "{}\t{}\t{:.4}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}/233",
            v.2,
            t.absorbed,
            t.absorbed as f64 / tm as f64,
            t.eligible,
            tm - t.absorbed,
            t.lit_rows,
            t.new_words,
            t.new_bytes,
            t.code_overflow,
            t.chain_max,
            t.exact
        );
    }
    println!("variant\tcontiguous_pieces\tmean_piece\trows_in_len1\tlen2-3\tlen4-7\tlen>=8");
    for (i, v) in variants.iter().enumerate() {
        let t = &tot[i];
        let a = t.absorbed.max(1) as f64;
        println!(
            "{}\t{}\t{:.3}\t{:.4}\t{:.4}\t{:.4}\t{:.4}",
            v.2,
            t.pieces,
            t.absorbed as f64 / t.pieces.max(1) as f64,
            t.piece_rows[0] as f64 / a,
            t.piece_rows[1] as f64 / a,
            t.piece_rows[2] as f64 / a,
            t.piece_rows[3] as f64 / a
        );
    }
}
