//! reconcile-screens: the two 18 December screens' measured arms side by side, one pin, one
//! thread. See ../FROZEN.md (committed before any of this ran) and ../README.md.
//!
//!   reconcile blocks FILE REPS PATTERN...   per block TSV: (1) both backward-search routes
//!   reconcile whole FILE REPS               whole-file candidate denominators for (1), each rep
//!   reconcile settle FILE REPS              (3): #3661's settleprice, plus one-interval timing
//!   reconcile route FILE NAME LIMIT [PATTERN] one route once over the first LIMIT blocks, for
//!                                           Cachegrind (NAME: scan front mtf rank12 ckpt decode)
//!
//! `blocks` columns. #3661's arm, copied from projected-ideas/bwtsearch (b48f8ce2 era, unchanged
//! logic): mtf_ns, rank12_ns (a full-length bit vector a distinct byte of all patterns),
//! search_ns (all patterns). Neon round 1 C3, reconstructed (its probe is not on master):
//! front_ns (`runs::front`), then per pattern ckpt_ns:P (a checkpoint table over the run records
//! for that pattern's alphabet only, every CK records: the row and each byte's count, plus
//! every byte's total for C), srch_ns:P (backward search, a rank by binary search to the
//! checkpoint then a scan of records), steps:P (records scanned), kib:P (table size). Both:
//! decode_ns (`decode_block`, OpenCells, as #3661). Counts: bwt:P (#3661), run:P (Neon),
//! out:P (naive on the decoded block). All times are minima of REPS; scan is timed once.
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{decode_block, Kernels, Scratch};
use std::time::Instant;

type K = mibz2::bwt::OpenCells;

/// checkpoint interval in run records
const CK: usize = 64;

// ---- #3661's arm, verbatim logic -------------------------------------------------------------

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
    // SAFETY: research harness, run only where AVX2 is detected (checked in main)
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

fn search_3661(pats: &[Vec<u8>], ranks: &[(u8, Rank)], counts: &[u32; 256], n: usize) -> Vec<u64> {
    let mut cc = [0u32; 257];
    for c in 0..256 {
        cc[c + 1] = cc[c] + counts[c];
    }
    pats.iter()
        .map(|p| {
            let (mut lo, mut hi) = (0u32, n as u32);
            for &c in p.iter().rev() {
                let r = &ranks.iter().find(|(x, _)| *x == c).unwrap().1;
                lo = cc[c as usize] + r.rank(lo as usize);
                hi = cc[c as usize] + r.rank(hi as usize);
                if lo >= hi {
                    break;
                }
            }
            u64::from(hi.saturating_sub(lo))
        })
        .collect()
}

// ---- Neon round 1 C3, reconstructed: run records, one query's alphabet ------------------------

/// checkpoints every CK records over L's run records (byte << 8 | length)
struct Ckpt {
    alpha: Vec<u8>,
    /// each checkpoint's first row
    row: Vec<u32>,
    /// occurrences of alpha[j] before checkpoint k: occ[k * alpha.len() + j]
    occ: Vec<u32>,
    /// C[c]: rows of bytes below c
    cc: [u32; 257],
}

fn ckpt_build(recs: &[u16], alpha: &[u8]) -> Ckpt {
    let na = alpha.len();
    let mut slot = [u8::MAX; 256];
    for (j, &c) in alpha.iter().enumerate() {
        slot[c as usize] = j as u8;
    }
    let k = recs.len().div_ceil(CK) + 1;
    let mut row = Vec::with_capacity(k);
    let mut occ = Vec::with_capacity(k * na);
    let mut tot = [0u32; 256];
    let mut run = vec![0u32; na];
    let mut r = 0u32;
    for (i, &x) in recs.iter().enumerate() {
        if i % CK == 0 {
            row.push(r);
            occ.extend_from_slice(&run);
        }
        let (c, len) = ((x >> 8) as usize, u32::from(x & 0xff));
        tot[c] += len;
        let s = slot[c];
        if s != u8::MAX {
            run[s as usize] += len;
        }
        r += len;
    }
    let mut cc = [0u32; 257];
    for c in 0..256 {
        cc[c + 1] = cc[c] + tot[c];
    }
    Ckpt {
        alpha: alpha.to_vec(),
        row,
        occ,
        cc,
    }
}

impl Ckpt {
    fn bytes(&self) -> usize {
        4 * (self.row.len() + self.occ.len() + 257)
    }
    /// occurrences of alpha[j] (byte c) in L[..i], and the records scanned
    #[inline]
    fn rank(&self, recs: &[u16], j: usize, c: u8, i: u32) -> (u32, u64) {
        let k = self.row.partition_point(|&r| r <= i) - 1;
        let mut r = self.row[k];
        let mut acc = self.occ[k * self.alpha.len() + j];
        let mut steps = 0u64;
        let mut q = k * CK;
        while r < i && q < recs.len() {
            let x = recs[q];
            let len = u32::from(x & 0xff);
            if (x >> 8) as u8 == c {
                acc += len.min(i - r);
            }
            r += len;
            q += 1;
            steps += 1;
        }
        (acc, steps)
    }
    fn count(&self, recs: &[u16], p: &[u8], n: u32) -> (u64, u64) {
        let (mut lo, mut hi, mut steps) = (0u32, n, 0u64);
        for &c in p.iter().rev() {
            let j = self.alpha.iter().position(|&x| x == c).unwrap();
            let (a, s1) = self.rank(recs, j, c, lo);
            let (b, s2) = self.rank(recs, j, c, hi);
            steps += s1 + s2;
            lo = self.cc[c as usize] + a;
            hi = self.cc[c as usize] + b;
            if lo >= hi {
                break;
            }
        }
        (u64::from(hi.saturating_sub(lo)), steps)
    }
}

fn alphabet(p: &[u8]) -> Vec<u8> {
    let mut a = p.to_vec();
    a.sort();
    a.dedup();
    a
}

fn naive(h: &[u8], p: &[u8]) -> u64 {
    if p.len() > h.len() {
        return 0;
    }
    h.windows(p.len()).filter(|w| *w == p).count() as u64
}

fn pats_of(a: &[String]) -> Vec<Vec<u8>> {
    a.iter()
        .map(|s| s.replace("\\n", "\n").into_bytes())
        .collect()
}

fn ns(t: Instant) -> u128 {
    t.elapsed().as_nanos()
}

fn blocks(data: &[u8], reps: usize, names: &[String]) {
    let pats = pats_of(names);
    let mut bytes: Vec<u8> = pats.iter().flatten().copied().collect();
    bytes.sort();
    bytes.dedup();
    let alphas: Vec<Vec<u8>> = pats.iter().map(|p| alphabet(p)).collect();
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(data));
    let mut s = Scratch::<K>::default();
    let mut runs = mibz2::runs::Runs::default();
    let (mut out, mut ll, mut spent) = (Vec::new(), Vec::new(), Vec::new());
    print!("block\tn\tscan_ns\tmtf_ns\trank12_ns\tsearch_ns\tfront_ns\tdecode_ns\trecords");
    for p in names {
        print!("\tckpt_ns:{p}\tsrch_ns:{p}\tsteps:{p}\tkib:{p}\tbwt:{p}\trun:{p}\tout:{p}");
    }
    println!();
    let mut idx = 0;
    loop {
        let t = Instant::now();
        let ev = sc.next(std::mem::take(&mut spent)).unwrap();
        let scan_ns = ns(t);
        let Event::Block { symbols: b, .. } = ev else {
            break;
        };
        let mx = u128::MAX;
        let (mut mtf_ns, mut rank_ns, mut search_ns, mut front_ns, mut dec_ns) = (mx, mx, mx, mx, mx);
        let mut ck_ns = vec![mx; pats.len()];
        let mut sr_ns = vec![mx; pats.len()];
        let (mut found, mut runc, mut steps, mut kib) = (
            vec![0u64; pats.len()],
            vec![0u64; pats.len()],
            vec![0u64; pats.len()],
            vec![0f64; pats.len()],
        );
        let mut n = 0;
        for _ in 0..reps {
            // #3661
            let mut counts = [0u32; 256];
            let t = Instant::now();
            n = mibz2::mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
            mtf_ns = mtf_ns.min(ns(t));
            let t = Instant::now();
            let ranks: Vec<(u8, Rank)> = bytes.iter().map(|&c| (c, rank_of(&ll[..n], c))).collect();
            rank_ns = rank_ns.min(ns(t));
            let t = Instant::now();
            found = search_3661(&pats, &ranks, &counts, n);
            search_ns = search_ns.min(ns(t));
            std::hint::black_box(&found);
            // Neon, reconstructed
            let t = Instant::now();
            let n2 = mibz2::runs::front(&b, &mut runs, k).unwrap();
            front_ns = front_ns.min(ns(t));
            assert_eq!(n, n2);
            let recs = runs.records();
            for (j, p) in pats.iter().enumerate() {
                let t = Instant::now();
                let ck = ckpt_build(recs, &alphas[j]);
                ck_ns[j] = ck_ns[j].min(ns(t));
                let t = Instant::now();
                let (c, st) = ck.count(recs, p, n as u32);
                sr_ns[j] = sr_ns[j].min(ns(t));
                runc[j] = c;
                steps[j] = st;
                kib[j] = ck.bytes() as f64 / 1024.0;
                std::hint::black_box(c);
            }
            // decode, as #3661
            let t = Instant::now();
            out.clear();
            decode_block(&b, k, &mut s, &mut out).unwrap();
            dec_ns = dec_ns.min(ns(t));
        }
        let recs = runs.records().len();
        print!(
            "{idx}\t{}\t{scan_ns}\t{mtf_ns}\t{rank_ns}\t{search_ns}\t{front_ns}\t{dec_ns}\t{recs}",
            out.len()
        );
        let _ = n;
        for (j, p) in pats.iter().enumerate() {
            print!(
                "\t{}\t{}\t{}\t{:.1}\t{}\t{}\t{}",
                ck_ns[j],
                sr_ns[j],
                steps[j],
                kib[j],
                found[j],
                runc[j],
                naive(&out, p)
            );
        }
        println!();
        spent = b.syms;
        idx += 1;
    }
}

/// whole-file loops: every candidate for Neon's 553.7 ms "full decode" and its 185.6 ms
fn whole(data: &[u8], reps: usize) {
    let k = Kernels::detect();
    println!("rep\troute\tms\tbytes");
    for rep in 0..reps {
        let t = Instant::now();
        let v = mibz2::decode(data).unwrap();
        println!("{rep}\tdecode\t{:.2}\t{}", ns(t) as f64 / 1e6, v.len());
        drop(v);
        let t = Instant::now();
        let v = mibz2::decode_parallel(data, 1).unwrap();
        println!("{rep}\tdecode_parallel_1\t{:.2}\t{}", ns(t) as f64 / 1e6, v.len());
        drop(v);
        // scan alone, scan + front, scan + mtf, scan + decode_block (one pass, one Vec a block)
        for route in ["scan", "scan+front", "scan+mtf", "scan+decode_block", "scan+decode_block_append"] {
            let mut sc = Scanner::new(SliceSource(data));
            let mut s = Scratch::<K>::default();
            let mut runs = mibz2::runs::Runs::default();
            let (mut out, mut ll, mut spent) = (Vec::new(), Vec::new(), Vec::new());
            let mut total = 0usize;
            let t = Instant::now();
            while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut spent)).unwrap() {
                match route {
                    "scan" => {}
                    "scan+front" => total += mibz2::runs::front(&b, &mut runs, k).unwrap(),
                    "scan+mtf" => {
                        let mut counts = [0u32; 256];
                        total += mibz2::mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
                    }
                    "scan+decode_block" => {
                        out.clear();
                        decode_block(&b, k, &mut s, &mut out).unwrap();
                        total += out.len();
                    }
                    _ => {
                        decode_block(&b, k, &mut s, &mut out).unwrap();
                        total = out.len();
                    }
                }
                spent = b.syms;
            }
            println!("{rep}\t{route}\t{:.2}\t{total}", ns(t) as f64 / 1e6);
            std::hint::black_box(&out);
        }
    }
}

/// (3): #3661's settleprice (per 8 KiB piece, a timer pair each) and the same work timed in
/// one interval a block (pieces warmed first, all of them, as the walk leaves them: a block's
/// 879 KiB does not fit L1, so the one-interval figure is the L2-warm figure; both reported)
fn settle(data: &[u8], reps: usize) {
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(data));
    let mut s = Scratch::<K>::default();
    let mut out = Vec::new();
    let mut spent = Vec::new();
    println!("block\tn\tsettle_ns\tcrc_ns\tsettle_whole_ns\tcrc_whole_ns\ttimer_pair_ns\tclean_pieces\tpieces");
    let mut idx = 0;
    // the cost of one timed empty interval
    let mut tp = u128::MAX;
    for _ in 0..10_000 {
        let t = Instant::now();
        tp = tp.min(ns(t));
    }
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut spent)).unwrap() {
        out.clear();
        decode_block(&b, k, &mut s, &mut out).unwrap();
        let (mut bs, mut bc, mut ws, mut wc) = (u128::MAX, u128::MAX, u128::MAX, u128::MAX);
        let mut clean = 0;
        for _ in 0..reps {
            // #3661, verbatim
            let mut t_ns = 0u128;
            let mut state = !0u32;
            clean = 0;
            for piece in out.chunks(8192) {
                std::hint::black_box(piece.iter().step_by(64).fold(0u8, |x, y| x ^ y));
                let t = Instant::now();
                match mibz2::crc::try_update_clean_rle1_with(state, piece, k) {
                    Some(x) => {
                        state = x;
                        clean += 1;
                    }
                    None => state = mibz2::crc::update_with(state, piece, k),
                }
                t_ns += ns(t);
            }
            std::hint::black_box(state);
            bs = bs.min(t_ns);
            let mut t_ns = 0u128;
            let mut state = !0u32;
            for piece in out.chunks(8192) {
                std::hint::black_box(piece.iter().step_by(64).fold(0u8, |x, y| x ^ y));
                let t = Instant::now();
                state = mibz2::crc::update_with(state, piece, k);
                t_ns += ns(t);
            }
            std::hint::black_box(state);
            bc = bc.min(t_ns);
            // one interval a block
            std::hint::black_box(out.iter().step_by(64).fold(0u8, |x, y| x ^ y));
            let t = Instant::now();
            let mut state = !0u32;
            for piece in out.chunks(8192) {
                state = match mibz2::crc::try_update_clean_rle1_with(state, piece, k) {
                    Some(x) => x,
                    None => mibz2::crc::update_with(state, piece, k),
                };
            }
            std::hint::black_box(state);
            ws = ws.min(ns(t));
            std::hint::black_box(out.iter().step_by(64).fold(0u8, |x, y| x ^ y));
            let t = Instant::now();
            let mut state = !0u32;
            for piece in out.chunks(8192) {
                state = mibz2::crc::update_with(state, piece, k);
            }
            std::hint::black_box(state);
            wc = wc.min(ns(t));
        }
        println!(
            "{idx}\t{}\t{bs}\t{bc}\t{ws}\t{wc}\t{tp}\t{clean}\t{}",
            out.len(),
            out.len().div_ceil(8192)
        );
        spent = b.syms;
        idx += 1;
    }
}

/// one route, once a block, over the first `limit` blocks (for Cachegrind's Ir)
fn route(data: &[u8], name: &str, limit: usize, pat: &[u8]) {
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(data));
    let mut s = Scratch::<K>::default();
    let mut runs = mibz2::runs::Runs::default();
    let (mut out, mut ll, mut spent) = (Vec::new(), Vec::new(), Vec::new());
    let alpha = alphabet(pat);
    let pats = vec![pat.to_vec()];
    let mut total = 0u64;
    let mut bytes = 0usize;
    let mut i = 0;
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut spent)).unwrap() {
        if i == limit {
            break;
        }
        let mut counts = [0u32; 256];
        match name {
            "scan" => {}
            "front" => {
                mibz2::runs::front(&b, &mut runs, k).unwrap();
            }
            "ckpt" => {
                let n = mibz2::runs::front(&b, &mut runs, k).unwrap();
                let ck = ckpt_build(runs.records(), &alpha);
                total += ck.count(runs.records(), pat, n as u32).0;
            }
            "mtf" => {
                mibz2::mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
            }
            "rank12" => {
                let n = mibz2::mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
                let ranks: Vec<(u8, Rank)> = alpha.iter().map(|&c| (c, rank_of(&ll[..n], c))).collect();
                total += search_3661(&pats, &ranks, &counts, n)[0];
            }
            "decode" => {
                out.clear();
                decode_block(&b, k, &mut s, &mut out).unwrap();
            }
            _ => panic!("route {name}"),
        }
        // every route's output length, from the block itself, for Ir per output byte
        bytes += b.syms.len();
        spent = b.syms;
        i += 1;
    }
    eprintln!("route {name}: {i} blocks, {total} matches, {bytes} symbols");
}

fn main() {
    assert!(std::is_x86_feature_detected!("avx2"));
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[2]).unwrap();
    match a[1].as_str() {
        "blocks" => blocks(&data, a[3].parse().unwrap(), &a[4..]),
        "whole" => whole(&data, a[3].parse().unwrap()),
        "settle" => settle(&data, a[3].parse().unwrap()),
        "route" => route(
            &data,
            &a[3],
            a[4].parse().unwrap(),
            a.get(5).map_or(b"\"Q5\"".to_vec(), |p| p.replace("\\n", "\n").into_bytes()).as_slice(),
        ),
        m => panic!("mode {m}"),
    }
}
