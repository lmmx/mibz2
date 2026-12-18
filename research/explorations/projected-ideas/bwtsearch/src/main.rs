//! Lane (c) kill measurement: count a pattern's occurrences in each bzip2 block by backward
//! search on the block's BWT string (the move-to-front output, `ll`), without building the
//! inverse permutation, walking or spelling; against decoding the block with the workers'
//! kernel. Exactness is checked against a naive count on the decoded block.
//!
//!   bwtsearch FILE.bz2 REPS PATTERN...
//!
//! Per block (stdout TSV): scan_ns (Huffman, shared by both routes), mtf_ns, rank_ns (bit vectors
//! and per-word ranks for the patterns' bytes), search_ns (all patterns), decode_ns
//! (`decode_block`: move-to-front, construction, walk, RLE1, CRC), then per pattern the
//! backward-search count and the count in the decoded output.
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{decode_block, Kernels, Scratch};
use std::time::Instant;

type K = mibz2::bwt::OpenCells;

/// one byte's rank structure: a bit a position, and the count before each 64-bit word
struct Rank {
    bits: Vec<u64>,
    before: Vec<u32>,
}

#[target_feature(enable = "avx2")]
unsafe fn masks(l: &[u8], c: u8, bits: &mut [u64]) {
    use std::arch::x86_64::*;
    let v = _mm256_set1_epi8(c as i8);
    let chunks = l.len() / 64;
    for w in 0..chunks {
        let p = l.as_ptr().add(64 * w);
        let a = _mm256_movemask_epi8(_mm256_cmpeq_epi8(
            _mm256_loadu_si256(p as *const __m256i),
            v,
        )) as u32 as u64;
        let b = _mm256_movemask_epi8(_mm256_cmpeq_epi8(
            _mm256_loadu_si256(p.add(32) as *const __m256i),
            v,
        )) as u32 as u64;
        bits[w] = a | (b << 32);
    }
    let mut last = 0u64;
    for (i, &x) in l[64 * chunks..].iter().enumerate() {
        last |= u64::from(x == c) << i;
    }
    if l.len() % 64 != 0 {
        bits[chunks] = last;
    }
}

fn rank_of(l: &[u8], c: u8) -> Rank {
    let words = l.len().div_ceil(64);
    let mut bits = vec![0u64; words];
    unsafe { masks(l, c, &mut bits) };
    let mut before = Vec::with_capacity(words + 1);
    let mut acc = 0u32;
    for &w in &bits {
        before.push(acc);
        acc += w.count_ones();
    }
    before.push(acc);
    Rank { bits, before }
}

impl Rank {
    /// occurrences of the byte in l[..i]
    #[inline]
    fn rank(&self, i: usize) -> u32 {
        let (w, b) = (i / 64, i % 64);
        let low = if b == 0 {
            0
        } else {
            (self.bits[w] << (64 - b)).count_ones()
        };
        self.before[w] + low
    }
}

fn naive(h: &[u8], p: &[u8]) -> u64 {
    if p.len() > h.len() {
        return 0;
    }
    h.windows(p.len()).filter(|w| *w == p).count() as u64
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let reps: usize = a[2].parse().unwrap();
    let pats: Vec<Vec<u8>> = a[3..]
        .iter()
        .map(|s| s.replace("\\n", "\n").into_bytes())
        .collect();
    let mut bytes: Vec<u8> = pats.iter().flatten().copied().collect();
    bytes.sort();
    bytes.dedup();
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut s = Scratch::<K>::default();
    let mut out = Vec::new();
    let mut ll = Vec::new();
    let mut spent = Vec::new();
    print!("block\tn\tscan_ns\tmtf_ns\trank_ns\tsearch_ns\tdecode_ns");
    for p in &a[3..] {
        print!("\tbwt:{p}\tout:{p}");
    }
    println!();
    let mut idx = 0;
    loop {
        let t = Instant::now();
        let ev = sc.next(std::mem::take(&mut spent)).unwrap();
        let scan_ns = t.elapsed().as_nanos();
        let Event::Block { symbols: b, .. } = ev else {
            break;
        };
        let (mut mtf_ns, mut rank_ns, mut search_ns, mut dec_ns) =
            (u128::MAX, u128::MAX, u128::MAX, u128::MAX);
        let mut found = vec![0u64; pats.len()];
        for _ in 0..reps {
            let mut counts = [0u32; 256];
            let t = Instant::now();
            let n = mibz2::mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
            mtf_ns = mtf_ns.min(t.elapsed().as_nanos());
            let t = Instant::now();
            let ranks: Vec<(u8, Rank)> = bytes.iter().map(|&c| (c, rank_of(&ll[..n], c))).collect();
            rank_ns = rank_ns.min(t.elapsed().as_nanos());
            let t = Instant::now();
            // C[c]: bytes smaller than c
            let mut cc = [0u32; 257];
            for c in 0..256 {
                cc[c + 1] = cc[c] + counts[c];
            }
            for (j, p) in pats.iter().enumerate() {
                let (mut lo, mut hi) = (0u32, n as u32);
                for &c in p.iter().rev() {
                    let r = &ranks.iter().find(|(x, _)| *x == c).unwrap().1;
                    lo = cc[c as usize] + r.rank(lo as usize);
                    hi = cc[c as usize] + r.rank(hi as usize);
                    if lo >= hi {
                        break;
                    }
                }
                found[j] = u64::from(hi.saturating_sub(lo));
            }
            search_ns = search_ns.min(t.elapsed().as_nanos());
            let t = Instant::now();
            out.clear();
            decode_block(&b, k, &mut s, &mut out).unwrap();
            dec_ns = dec_ns.min(t.elapsed().as_nanos());
        }
        print!(
            "{idx}\t{}\t{scan_ns}\t{mtf_ns}\t{rank_ns}\t{search_ns}\t{dec_ns}",
            out.len()
        );
        for (j, p) in pats.iter().enumerate() {
            print!("\t{}\t{}", found[j], naive(&out, p));
        }
        println!();
        spent = b.syms;
        idx += 1;
    }
}
