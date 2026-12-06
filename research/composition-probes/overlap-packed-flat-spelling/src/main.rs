#![forbid(unsafe_code)]

//! Overlap-Packed & DAG-Inherited Flat Spelling Arenas (`decoder-composition--overlap-packed-flat-spelling`).
//!
//! Standalone `#![forbid(unsafe_code)]` probe evaluating exact substring containment (`S1`),
//! Matchtigs-style greedy suffix-prefix superstrings (`S2`), cache-aware hot-cold superstrings
//! with deliberate hot isolation (`S3`), pure frequency-sorted locality control (`S4`), and
//! paid online zero-search top-down DAG span inheritance (`S5` / `S5b` / `S5c`) across:
//! - R1: `Open^1(L=16)` (shipped default 4-lane walk)
//! - R2a: `Open^1(L=4)` (deep single-level 4-lane walk)
//! - R2b: `Open^2(16,4)` (iterated 2-level 4-lane walk, PR #2319 spelling-explosion regime)
//! - R3: `top_3gram_flat_c32_1lane` (`v5h_fused_surgical` + 1-lane 32B-chunk consumer)

#[path = "../../../permutation-constructor-probes/top3gram-flat-c32/src/constructors.rs"]
mod constructors;
#[allow(dead_code)]
#[path = "../../../permutation-constructor-probes/top3gram-flat-c32/src/endpoint_ind.rs"]
mod endpoint_ind;
#[allow(dead_code)]
#[path = "../../../permutation-constructor-probes/top3gram-flat-c32/src/endpoint_v4b.rs"]
mod endpoint_v4b;
#[allow(dead_code)]
#[path = "../../../permutation-constructor-probes/top3gram-flat-c32/src/endpoint_v4c.rs"]
mod endpoint_v4c;
#[allow(dead_code)]
#[path = "../../../permutation-constructor-probes/top3gram-flat-c32/src/open_core.rs"]
mod open_core;
#[allow(dead_code)]
#[path = "../../../permutation-constructor-probes/top3gram-multisentinel-induction/src/v5_multisentinel.rs"]
mod v5_multisentinel;

mod open;
mod packer;
#[allow(dead_code)]
mod v5_opt;

use std::collections::HashMap;
use std::env;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::time::Instant;

use constructors::{consume_flat_c32_1lane, FlatSpanMap, INLINE32};
use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, BLOCK_MAGIC};
use mibz2::bwt::{build, walk, InverseBwt, Segmented, TVector};
use mibz2::crc;
use mibz2::rle;
use mibz2::runs::{self, Runs};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{decode_block, Kernels, Scratch};

use open::{
    repack_perm_long, walk_perm_4lane, DagMode, Kernel, LabelledPerm, Level2Scratch, RepackMode,
    Selection, WalkArena,
};
use packer::{
    pack_containment, pack_hot_cold_local, pack_hot_only, pack_matchtig_size, pack_unpacked,
    verify_packed_arena, PackStats,
};
use v5_opt::{construct_v5h_with_order, V5MatOrder, V5OptScratch};

/// Exact zero-alloc Linux thread-CPU nanosecond reader (`/proc/thread-self/schedstat` field 0).
struct ThreadCpuClock {
    file: Option<File>,
    buf: [u8; 128],
}

impl ThreadCpuClock {
    fn new() -> Self {
        let file = File::open("/proc/thread-self/schedstat").ok();
        Self {
            file,
            buf: [0u8; 128],
        }
    }

    fn read_ns(&mut self) -> u64 {
        let Some(ref mut f) = self.file else {
            return 0;
        };
        if f.seek(SeekFrom::Start(0)).is_err() {
            return 0;
        }
        let Ok(n) = f.read(&mut self.buf) else {
            return 0;
        };
        let mut val = 0u64;
        for &b in &self.buf[..n] {
            if b.is_ascii_digit() {
                val = val.wrapping_mul(10).wrapping_add(u64::from(b - b'0'));
            } else {
                break;
            }
        }
        val
    }
}

/// Bit writer for assembling canonical `wikidata.bz2` from `origin/bench-data` windows.
struct BitWriter {
    out: Vec<u8>,
    acc: u64,
    bits: u32,
}

impl BitWriter {
    fn new() -> Self {
        Self {
            out: Vec::new(),
            acc: 0,
            bits: 0,
        }
    }
    fn put(&mut self, v: u64, n: u32) {
        self.acc = (self.acc << n) | (v & ((1u64 << n) - 1));
        self.bits += n;
        while self.bits >= 8 {
            self.bits -= 8;
            self.out.push((self.acc >> self.bits) as u8);
        }
    }
    fn finish(mut self) -> Vec<u8> {
        if self.bits > 0 {
            self.out.push((self.acc << (8 - self.bits)) as u8);
        }
        self.out
    }
}

fn find_block_magic(data: &[u8]) -> Option<u64> {
    let total = data.len() as u64 * 8;
    if total < 48 {
        return None;
    }
    for bit in 0..=total - 48 {
        let mut br = Bits::at(data, bit);
        let hi = u64::from(br.bits(24));
        let lo = u64::from(br.bits(24));
        if ((hi << 24) | lo) == BLOCK_MAGIC {
            return Some(bit);
        }
    }
    None
}

/// Assemble canonical `wikidata.bz2` from the 12 `w00.bin..w11.bin` window files
/// matching `examples/windows.rs` + `bench/wikidata.py` bit-for-bit.
fn cmd_build_wikidata(win_dir: &str, out_path: &str) {
    let kernels = Kernels::detect();
    let mut combined = Vec::new();
    let mut total_blocks = 0usize;
    for i in 0..12 {
        let name = format!("w{i:02}.bin");
        let path = Path::new(win_dir).join(&name);
        let data = fs::read(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        let Some(mut pos) = find_block_magic(&data) else {
            panic!("no block magic in {name}");
        };
        let mut level = 9u32;
        let mut blocks: Vec<(u64, u64, u32)> = Vec::new();
        let mut scratch = Scratch::<Segmented>::default();
        let mut dec_out = Vec::new();
        let mut syms_buf = Vec::new();
        loop {
            let mut br = Bits::at(&data, pos);
            let start = pos;
            let item = read_item(&mut br, level, syms_buf);
            if br.overran() {
                break;
            }
            let end = br.bit_pos();
            match item {
                Ok(Item::Block(sym)) => {
                    dec_out.clear();
                    let crc = decode_block(&sym, kernels, &mut scratch, &mut dec_out)
                        .unwrap_or_else(|k| panic!("{name}: block at {start}: {k}"));
                    syms_buf = sym.syms;
                    blocks.push((start, end, crc));
                    pos = end;
                }
                Ok(Item::End(_)) => {
                    let at = end.div_ceil(8) as usize;
                    match data.get(at..at + 4) {
                        Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => {
                            level = u32::from(l - b'0');
                            pos = (at as u64 + 4) * 8;
                            syms_buf = Vec::new();
                        }
                        _ => break,
                    }
                }
                Err(_) => break,
            }
        }
        total_blocks += blocks.len();
        let mut w = BitWriter::new();
        w.put(u64::from(u32::from_be_bytes(*b"BZh9")), 32);
        for &(s, e, _) in &blocks {
            let mut br = Bits::at(&data, s);
            let mut left = e - s;
            while left > 0 {
                let take = left.min(32) as u32;
                w.put(br.bits(take) as u64, take);
                left -= u64::from(take);
            }
        }
        w.put(0x1772_4538_5090, 48);
        w.put(u64::from(mibz2::combine(blocks.iter().map(|b| b.2))), 32);
        combined.extend_from_slice(&w.finish());
    }
    fs::write(out_path, &combined).expect("write wikidata.bz2");
    println!(
        "Built {out_path}: {} bytes, {total_blocks} blocks",
        combined.len()
    );
}

/// Exact production `OpenCells` admission predicate (matches `src/open.rs`).
fn prod_open_admits(records: &[u16], n: usize, p: u32) -> bool {
    if n == 0 || n > 900_000 || (p as usize) >= n {
        return false;
    }
    let r = records.len();
    if r * 64 < n || r * 100 >= n * 21 {
        return false;
    }
    if r * 10 < n {
        return true;
    }
    let cap_m = 256_000u32.min((n as u64 * 27 / 100) as u32);
    let mut pos = 0u32;
    let mut i = 0usize;
    let mut m = 0u32;
    let mut ns = 0usize;
    while i < r {
        let rec = records[i];
        let c = (rec >> 8) as u8;
        let mut w = u32::from(rec & 255);
        i += 1;
        while i < r && (records[i] >> 8) as u8 == c {
            w += u32::from(records[i] & 255);
            i += 1;
        }
        let end = pos + w;
        if w > 16 && (pos..end).contains(&p) {
            if pos < p {
                ns += 1;
            }
            m += 1;
            if p + 1 < end {
                ns += 1;
            }
        } else if w <= 16 {
            m += w;
        } else {
            ns += 1;
        }
        pos = end;
    }
    m <= cap_m && ns <= 16_384
}

struct CorpusBlock {
    #[allow(dead_code)]
    index: usize,
    records: Vec<u16>,
    n: usize,
    orig_ptr: u32,
    expected_bwt_out: Vec<u8>,
}

fn load_open_blocks(path: &str) -> Vec<CorpusBlock> {
    let data = fs::read(path).expect("read bz2");
    let kernels = Kernels::detect();
    let mut scanner = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut seg = Segmented::default();
    let mut blocks = Vec::new();
    let mut idx = 0usize;
    loop {
        match scanner.next(syms).expect("scan block") {
            Event::Done => break,
            Event::Block { symbols, .. } => {
                let mut r_obj = Runs::default();
                let n = runs::front(&symbols, &mut r_obj, kernels).expect("runs::front");
                let p = symbols.orig_ptr;
                let expected_crc = symbols.crc;
                let records = r_obj.records().to_vec();
                if prod_open_admits(&records, n, p) {
                    let mut bwt_out = Vec::new();
                    assert!(seg.invert_runs(&r_obj, n, p, &mut bwt_out, kernels));
                    let mut final_out = Vec::new();
                    rle::unrle(&bwt_out, &mut final_out, kernels).expect("unrle");
                    assert_eq!(crc::crc32(&final_out, kernels), expected_crc);
                    blocks.push(CorpusBlock {
                        index: idx,
                        records,
                        n,
                        orig_ptr: p,
                        expected_bwt_out: bwt_out,
                    });
                }
                syms = symbols.syms;
                idx += 1;
            }
        }
    }
    blocks
}

fn encode_records_from_bwt_col(col: &[u8]) -> Vec<u16> {
    let mut records = Vec::new();
    let mut i = 0usize;
    while i < col.len() {
        let c = col[i];
        let mut w = 1usize;
        while i + w < col.len() && col[i + w] == c {
            w += 1;
        }
        let mut rem = w;
        while rem > 0 {
            let chunk = rem.min(127);
            records.push((u16::from(c) << 8) | (chunk as u16));
            rem -= chunk;
        }
        i += w;
    }
    records
}

/// Repack a `FlatSpanMap` (`top_3gram_flat_c32_1lane`) under `mode`, deduplicating exact
/// duplicate word strings first (so exact duplicates are separated from strict containment)
/// and verifying 100% byte equality on every span.
fn repack_flat_span_map(
    rep: &FlatSpanMap,
    mode: RepackMode,
    min_ov: usize,
    hot_frac: f64,
) -> (FlatSpanMap, PackStats, usize) {
    let m = rep.edges.len();
    let nw = rep.spans.len();
    let mut freqs = vec![0u64; nw];
    if rep.extra.is_empty() {
        for &e in &rep.edges {
            let c = (e >> rep.bits) as usize;
            freqs[c] += 1;
        }
    } else {
        for &c in &rep.extra {
            freqs[c as usize] += 1;
        }
    }

    // Deduplicate identical byte slices so `S1` reports strictly *proper* substring containment
    // rather than direct-mapped hash-table collisions from `v5h`.
    let mut unique_words: Vec<&[u8]> = Vec::with_capacity(nw);
    let mut unique_freqs: Vec<u64> = Vec::with_capacity(nw);
    let mut code_to_unique: Vec<usize> = vec![usize::MAX; nw];
    let mut dedup_map: HashMap<&[u8], usize> = HashMap::with_capacity(nw);
    let mut exact_dup_bytes = 0usize;
    for code in 0..nw {
        if freqs[code] == 0 {
            continue;
        }
        let sp = rep.spans[code];
        let len = (sp >> 32) as usize;
        let start = sp as u32 as usize;
        let w = &rep.spelling[start..start + len];
        if let Some(&uid) = dedup_map.get(w) {
            code_to_unique[code] = uid;
            unique_freqs[uid] += freqs[code];
            exact_dup_bytes += len;
        } else {
            let uid = unique_words.len();
            dedup_map.insert(w, uid);
            unique_words.push(w);
            unique_freqs.push(freqs[code]);
            code_to_unique[code] = uid;
        }
    }

    let packed = match mode {
        RepackMode::S0Unpacked => pack_unpacked(&unique_words, INLINE32),
        RepackMode::S1Contain => pack_containment(&unique_words, INLINE32),
        RepackMode::S2MatchtigSize => pack_matchtig_size(&unique_words, min_ov, INLINE32),
        RepackMode::S3HotColdLocal => {
            pack_hot_cold_local(&unique_words, &unique_freqs, hot_frac, min_ov, INLINE32)
        }
        RepackMode::S4HotOnly => pack_hot_only(&unique_words, &unique_freqs, INLINE32),
    };
    verify_packed_arena(&packed, &unique_words, INLINE32);

    let mut out = FlatSpanMap {
        n: rep.n,
        mark: rep.mark,
        bits: rep.bits,
        l3: rep.l3,
        r3: rep.r3,
        edges: rep.edges.clone(),
        extra: rep.extra.clone(),
        spans: rep.spans.clone(),
        spelling: packed.spelling,
    };
    for (code, &uid) in code_to_unique.iter().enumerate().take(nw) {
        if uid != usize::MAX {
            let (s, l) = packed.spans[uid];
            out.spans[code] = (u64::from(l) << 32) | u64::from(s);
        }
    }
    let _ = m;
    (out, packed.stats, exact_dup_bytes)
}

/// Also deduplicate `LONG` words cleanly when measuring `Open` containment so exact duplicates
/// from `endpoint.rs`'s 4K direct-mapped cache are accounted for separately from strict containment.
fn repack_perm_long_dedup(
    perm: &LabelledPerm,
    mode: RepackMode,
    min_ov: usize,
    hot_frac: f64,
) -> (LabelledPerm, PackStats, usize) {
    let dict_len = perm.lens.len();
    let mut freqs = vec![0u64; dict_len];
    let m = perm.m as usize;
    if perm.wide {
        for &c in &perm.extra[..m] {
            freqs[c as usize] += 1;
        }
    } else {
        for &e in &perm.edges[..m] {
            let c = (e >> perm.bits) as usize;
            freqs[c] += 1;
        }
    }
    let mut unique_words: Vec<&[u8]> = Vec::new();
    let mut unique_freqs: Vec<u64> = Vec::new();
    let mut code_to_uid: Vec<(usize, usize)> = Vec::new();
    let mut dedup_map: HashMap<&[u8], usize> = HashMap::new();
    let mut exact_dup_bytes = 0usize;
    for (code, &freq) in freqs.iter().enumerate().take(dict_len) {
        if perm.lens[code] == open::open2::LONG && freq > 0 {
            let (s, e) = open::open2::long_bounds(&perm.inline16[code]);
            let w = &perm.spelling[s..e];
            if let Some(&uid) = dedup_map.get(w) {
                code_to_uid.push((code, uid));
                unique_freqs[uid] += freq;
                exact_dup_bytes += w.len();
            } else {
                let uid = unique_words.len();
                dedup_map.insert(w, uid);
                unique_words.push(w);
                unique_freqs.push(freq);
                code_to_uid.push((code, uid));
            }
        }
    }

    let packed = match mode {
        RepackMode::S0Unpacked => pack_unpacked(&unique_words, 0),
        RepackMode::S1Contain => pack_containment(&unique_words, 0),
        RepackMode::S2MatchtigSize => pack_matchtig_size(&unique_words, min_ov, 0),
        RepackMode::S3HotColdLocal => {
            pack_hot_cold_local(&unique_words, &unique_freqs, hot_frac, min_ov, 0)
        }
        RepackMode::S4HotOnly => pack_hot_only(&unique_words, &unique_freqs, 0),
    };
    verify_packed_arena(&packed, &unique_words, 0);

    let mut out = perm.clone();
    out.spelling = packed.spelling;
    for &(code, uid) in &code_to_uid {
        let (s, l) = packed.spans[uid];
        out.inline16[code] = open::open2::long_slot(s, s + l);
    }
    (out, packed.stats, exact_dup_bytes)
}

fn col_to_expected_bwt(col: &[u8], orig_ptr: u32, tt: &mut TVector) -> Vec<u8> {
    let mut counts = [0u32; 256];
    for &b in col {
        counts[usize::from(b)] += 1;
    }
    build(col, &counts, tt);
    let mut out = Vec::with_capacity(col.len());
    walk(tt, orig_ptr, &mut out);
    out
}

/// Synthetic guard blocks (deterministic BWT columns for runs, random, and structured text).
fn make_guard_blocks() -> Vec<(&'static str, Vec<CorpusBlock>)> {
    let mut groups = Vec::new();
    let mut tt = TVector::default();
    // 1. guard_runs: 8 x 200k run-heavy BWT columns
    let mut runs_blks = Vec::new();
    for g in 0..8usize {
        let mut col = Vec::with_capacity(200_000);
        let mut s = 0x1234_5678u64 ^ (g as u64).wrapping_mul(0x9E37_79B9);
        while col.len() < 200_000 {
            s = s
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let b = ((s >> 32) % 8) as u8 + b'a';
            let len = (((s >> 40) % 64) + 8) as usize;
            let take = len.min(200_000 - col.len());
            col.resize(col.len() + take, b);
        }
        let orig_ptr = (g * 137 + 17) as u32;
        let expected_bwt_out = col_to_expected_bwt(&col, orig_ptr, &mut tt);
        let records = encode_records_from_bwt_col(&col);
        runs_blks.push(CorpusBlock {
            index: g,
            records,
            n: col.len(),
            orig_ptr,
            expected_bwt_out,
        });
    }
    groups.push(("guard_runs", runs_blks));

    // 2. guard_random: 8 x 100k pseudorandom BWT columns
    let mut rand_blks = Vec::new();
    for g in 0..8usize {
        let mut col = vec![0u8; 100_000];
        let mut s = 0xDEAD_BEEF_CAFEu64 ^ (g as u64).wrapping_mul(0xBF58_476D);
        for slot in &mut col {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1);
            *slot = (s >> 56) as u8;
        }
        let orig_ptr = (g * 97 + 11) as u32;
        let expected_bwt_out = col_to_expected_bwt(&col, orig_ptr, &mut tt);
        let records = encode_records_from_bwt_col(&col);
        rand_blks.push(CorpusBlock {
            index: g,
            records,
            n: col.len(),
            orig_ptr,
            expected_bwt_out,
        });
    }
    groups.push(("guard_random", rand_blks));

    // 3. guard_text: 8 x 40k synthetic clustered-ASCII BWT columns
    let mut text_blks = Vec::new();
    for g in 0..8usize {
        let mut col = Vec::with_capacity(40_000);
        let mut s = 0x55AA_1122u64 ^ (g as u64).wrapping_mul(0x94D0_49BB);
        let alph = b"abcdefghijklmnopqrstuvwxyz0123456789\":,{}[] \n";
        while col.len() < 40_000 {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1);
            let b = alph[((s >> 32) as usize) % alph.len()];
            let len = if (s >> 48).is_multiple_of(5) {
                (((s >> 40) % 24) + 2) as usize
            } else {
                1
            };
            let take = len.min(40_000 - col.len());
            col.resize(col.len() + take, b);
        }
        let orig_ptr = (g * 53 + 7) as u32;
        let expected_bwt_out = col_to_expected_bwt(&col, orig_ptr, &mut tt);
        let records = encode_records_from_bwt_col(&col);
        text_blks.push(CorpusBlock {
            index: g,
            records,
            n: col.len(),
            orig_ptr,
            expected_bwt_out,
        });
    }
    groups.push(("guard_text", text_blks));
    groups
}

/// Rule 0: Complete exactness verification across exhaustive finite BWTs, 233/233 Wikidata Open
/// blocks, and 24/24 synthetic guard blocks across every regime and arm.
fn cmd_verify(wikidata_path: &str) {
    println!("=== Stage 0: Rule 0 Exactness Verification ===");
    let mut kern = Kernel::default();
    let mut l2s = Level2Scratch::default();
    let mut v5s = V5OptScratch::default();
    let mut arena = WalkArena::default();
    let mut out = Vec::new();
    let mut scratch_out = Vec::new();
    let mut rep = FlatSpanMap::default();
    let mut tt = TVector::default();

    // 1. Exhaustive binary BWTs n = 1..=6 (all 2^n strings x all orig_ptr).
    let mut finite_checks = 0usize;
    for n in 1..=6usize {
        for bits_val in 0..(1u32 << n) {
            let mut col = vec![0u8; n];
            for (i, slot) in col.iter_mut().enumerate() {
                *slot = if ((bits_val >> i) & 1) == 1 {
                    b'b'
                } else {
                    b'a'
                };
            }
            let recs = encode_records_from_bwt_col(&col);
            let mut counts = [0u32; 256];
            for &b in &col {
                counts[usize::from(b)] += 1;
            }
            build(&col, &counts, &mut tt);
            for p in 0..n as u32 {
                let mut ref_out = Vec::new();
                walk(&tt, p, &mut ref_out);
                for &limit in &[1u32, 2, 4, 16] {
                    for &dm in &[DagMode::Standard, DagMode::TopDown, DagMode::TopDownHot] {
                        let (mut perm, _) =
                            kern.build_perm(&recs, n, p, limit, dm, &mut scratch_out);
                        out.clear();
                        walk_perm_4lane(&mut perm, n, &mut arena, &mut out);
                        assert_eq!(
                            out, ref_out,
                            "Open1 mismatch n={n} bits={bits_val} p={p} L={limit}"
                        );
                        finite_checks += 1;
                        if limit == 16 && dm == DagMode::Standard {
                            let mut p2 = LabelledPerm::default();
                            l2s.contract(&perm, 2, 16, &mut p2);
                            out.clear();
                            walk_perm_4lane(&mut p2, n, &mut arena, &mut out);
                            assert_eq!(out, ref_out, "Open2 mismatch n={n} bits={bits_val} p={p}");
                            finite_checks += 1;
                            for &rm in &[
                                RepackMode::S0Unpacked,
                                RepackMode::S1Contain,
                                RepackMode::S2MatchtigSize,
                                RepackMode::S3HotColdLocal,
                                RepackMode::S4HotOnly,
                            ] {
                                let (mut rp, _) = repack_perm_long(&p2, rm, 2, 0.90);
                                out.clear();
                                walk_perm_4lane(&mut rp, n, &mut arena, &mut out);
                                assert_eq!(out, ref_out, "repack Open2 mismatch");
                                finite_checks += 1;
                            }
                        }
                    }
                }
                if n >= 3 {
                    for &ord in &[
                        V5MatOrder::BandOrder,
                        V5MatOrder::TopDown,
                        V5MatOrder::TopDownShortMemo,
                        V5MatOrder::TopDownHot,
                    ] {
                        let st =
                            construct_v5h_with_order(&recs, n, p, false, ord, &mut v5s, &mut rep)
                                .expect("v5h finite");
                        if !st.declined {
                            out.clear();
                            consume_flat_c32_1lane(&rep, &mut out);
                            assert_eq!(
                                out, ref_out,
                                "v5h finite mismatch n={n} bits={bits_val} p={p}"
                            );
                            finite_checks += 1;
                        }
                    }
                }
            }
        }
    }
    println!(
        "  Exhaustive finite binary BWT checks (n=1..=6): {finite_checks}/{finite_checks} PASS"
    );

    // 2. All 233/233 canonical Open Wikidata blocks across R1, R2a, R2b, R3 and all arms!
    let blocks = load_open_blocks(wikidata_path);
    assert_eq!(
        blocks.len(),
        233,
        "expected 233 canonical Open Wikidata blocks"
    );
    let mut wiki_checks = 0usize;
    for (bi, blk) in blocks.iter().enumerate() {
        // R1: Open^1(16) S0, S5, S5b + S1..S4 repacking
        for &dm in &[DagMode::Standard, DagMode::TopDown, DagMode::TopDownHot] {
            let (mut p16, _) =
                kern.build_perm(&blk.records, blk.n, blk.orig_ptr, 16, dm, &mut scratch_out);
            out.clear();
            walk_perm_4lane(&mut p16, blk.n, &mut arena, &mut out);
            assert_eq!(out, blk.expected_bwt_out, "R1 Open1(16) mismatch blk {bi}");
            wiki_checks += 1;
            if dm == DagMode::Standard {
                for &rm in &[
                    RepackMode::S0Unpacked,
                    RepackMode::S1Contain,
                    RepackMode::S2MatchtigSize,
                    RepackMode::S3HotColdLocal,
                    RepackMode::S4HotOnly,
                ] {
                    let (mut rp, _, _) = repack_perm_long_dedup(&p16, rm, 4, 0.90);
                    out.clear();
                    walk_perm_4lane(&mut rp, blk.n, &mut arena, &mut out);
                    assert_eq!(
                        out, blk.expected_bwt_out,
                        "R1 repack {rm:?} mismatch blk {bi}"
                    );
                    wiki_checks += 1;
                }
                // R2b: Open^2(16, 4) + S0..S4 repacking
                let mut p2 = LabelledPerm::default();
                l2s.contract(&p16, 4, 16, &mut p2);
                out.clear();
                walk_perm_4lane(&mut p2, blk.n, &mut arena, &mut out);
                assert_eq!(
                    out, blk.expected_bwt_out,
                    "R2b Open2(16,4) mismatch blk {bi}"
                );
                wiki_checks += 1;
                for &rm in &[
                    RepackMode::S0Unpacked,
                    RepackMode::S1Contain,
                    RepackMode::S2MatchtigSize,
                    RepackMode::S3HotColdLocal,
                    RepackMode::S4HotOnly,
                ] {
                    let (mut rp, _, _) = repack_perm_long_dedup(&p2, rm, 4, 0.90);
                    out.clear();
                    walk_perm_4lane(&mut rp, blk.n, &mut arena, &mut out);
                    assert_eq!(
                        out, blk.expected_bwt_out,
                        "R2b repack {rm:?} mismatch blk {bi}"
                    );
                    wiki_checks += 1;
                }
            }
        }
        // R2a: Open^1(4) S0, S5, S5b + S1..S4 repacking
        for &dm in &[DagMode::Standard, DagMode::TopDown, DagMode::TopDownHot] {
            let (mut p4, _) =
                kern.build_perm(&blk.records, blk.n, blk.orig_ptr, 4, dm, &mut scratch_out);
            out.clear();
            walk_perm_4lane(&mut p4, blk.n, &mut arena, &mut out);
            assert_eq!(out, blk.expected_bwt_out, "R2a Open1(4) mismatch blk {bi}");
            wiki_checks += 1;
            if dm == DagMode::Standard {
                for &rm in &[
                    RepackMode::S1Contain,
                    RepackMode::S2MatchtigSize,
                    RepackMode::S3HotColdLocal,
                    RepackMode::S4HotOnly,
                ] {
                    let (mut rp, _, _) = repack_perm_long_dedup(&p4, rm, 4, 0.90);
                    out.clear();
                    walk_perm_4lane(&mut rp, blk.n, &mut arena, &mut out);
                    assert_eq!(
                        out, blk.expected_bwt_out,
                        "R2a repack {rm:?} mismatch blk {bi}"
                    );
                    wiki_checks += 1;
                }
            }
        }
        // R3: top_3gram_flat_c32_1lane S0, S5a, S5b, S5c + S1..S4 repacking
        for &ord in &[
            V5MatOrder::BandOrder,
            V5MatOrder::TopDown,
            V5MatOrder::TopDownShortMemo,
            V5MatOrder::TopDownHot,
        ] {
            let st = construct_v5h_with_order(
                &blk.records,
                blk.n,
                blk.orig_ptr,
                true,
                ord,
                &mut v5s,
                &mut rep,
            )
            .expect("v5h wiki");
            assert!(!st.declined, "admitted wikidata blk {bi} declined");
            out.clear();
            consume_flat_c32_1lane(&rep, &mut out);
            assert_eq!(
                out, blk.expected_bwt_out,
                "R3 v5h {ord:?} mismatch blk {bi}"
            );
            wiki_checks += 1;
            if ord == V5MatOrder::BandOrder {
                for &rm in &[
                    RepackMode::S0Unpacked,
                    RepackMode::S1Contain,
                    RepackMode::S2MatchtigSize,
                    RepackMode::S3HotColdLocal,
                    RepackMode::S4HotOnly,
                ] {
                    let (rrep, _, _) = repack_flat_span_map(&rep, rm, 4, 0.90);
                    out.clear();
                    consume_flat_c32_1lane(&rrep, &mut out);
                    assert_eq!(
                        out, blk.expected_bwt_out,
                        "R3 repack {rm:?} mismatch blk {bi}"
                    );
                    wiki_checks += 1;
                }
            }
        }
    }
    println!("  Canonical Wikidata 233/233 Open blocks x all regimes & arms: {wiki_checks}/{wiki_checks} PASS");

    // 3. Synthetic guard corpora (24 blocks)
    let guards = make_guard_blocks();
    let mut guard_checks = 0usize;
    for (gname, gblks) in &guards {
        for (gi, blk) in gblks.iter().enumerate() {
            for &dm in &[DagMode::Standard, DagMode::TopDown, DagMode::TopDownHot] {
                let (mut p16, _) =
                    kern.build_perm(&blk.records, blk.n, blk.orig_ptr, 16, dm, &mut scratch_out);
                out.clear();
                walk_perm_4lane(&mut p16, blk.n, &mut arena, &mut out);
                assert_eq!(
                    out, blk.expected_bwt_out,
                    "guard {gname}[{gi}] Open16 mismatch"
                );
                guard_checks += 1;
            }
            for &ord in &[
                V5MatOrder::BandOrder,
                V5MatOrder::TopDown,
                V5MatOrder::TopDownShortMemo,
                V5MatOrder::TopDownHot,
            ] {
                let st = construct_v5h_with_order(
                    &blk.records,
                    blk.n,
                    blk.orig_ptr,
                    true,
                    ord,
                    &mut v5s,
                    &mut rep,
                )
                .expect("v5h guard");
                if !st.declined {
                    out.clear();
                    consume_flat_c32_1lane(&rep, &mut out);
                    assert_eq!(
                        out, blk.expected_bwt_out,
                        "guard {gname}[{gi}] v5h mismatch"
                    );
                }
                guard_checks += 1;
            }
        }
    }
    println!("  Guard corpora (runs/random/text, 24 blocks): {guard_checks}/{guard_checks} PASS");
    println!("=== Rule 0 Exactness: ALL PASS (0 failures) ===");
}

#[derive(Default, Clone)]
struct RegimeCensusRow {
    regime: &'static str,
    blocks: usize,
    total_visits: u64,
    long_visits: u64,
    raw_spelling_b: usize,
    exact_dup_b: usize,
    live_words: usize,
    s0_unpacked_b: usize,
    s1_contain_b: usize,
    s1_contained_words: usize,
    s2_ov4_b: usize,
    s2_ov4_merges: usize,
    s2_ov2_b: usize,
    s2_ov2_merges: usize,
    s3_hot90_ov4_b: usize,
    s3_hot_words: usize,
    s3_hot_bytes: usize,
    s5a_dag_b: usize,
    s5a_hits: usize,
    s5a_saved_b: usize,
    s5b_dag_b: usize,
    s5b_hits: usize,
    s5b_saved_b: usize,
    s5c_dag_b: usize,
}

fn cmd_census(wikidata_path: &str, split: &str, out_tsv: &str) {
    let all = load_open_blocks(wikidata_path);
    let blocks = match split {
        "train" => &all[..117],
        "heldout" => &all[117..],
        _ => panic!("split must be train or heldout"),
    };
    let mut kern = Kernel::default();
    let mut l2s = Level2Scratch::default();
    let mut v5s = V5OptScratch::default();
    let mut scratch_out = Vec::new();
    let mut rep = FlatSpanMap::default();

    let mut r1 = RegimeCensusRow {
        regime: "R1_open16",
        blocks: blocks.len(),
        ..Default::default()
    };
    let mut r2a = RegimeCensusRow {
        regime: "R2a_open4",
        blocks: blocks.len(),
        ..Default::default()
    };
    let mut r2b = RegimeCensusRow {
        regime: "R2b_open2_16_4",
        blocks: blocks.len(),
        ..Default::default()
    };
    let mut r3 = RegimeCensusRow {
        regime: "R3_top3gram",
        blocks: blocks.len(),
        ..Default::default()
    };

    let accum_open = |row: &mut RegimeCensusRow, perm: &LabelledPerm| {
        row.total_visits += u64::from(perm.m);
        let m = perm.m as usize;
        if perm.wide {
            for &c in &perm.extra[..m] {
                if perm.lens[c as usize] == open::open2::LONG {
                    row.long_visits += 1;
                }
            }
        } else {
            for &e in &perm.edges[..m] {
                let c = (e >> perm.bits) as usize;
                if perm.lens[c] == open::open2::LONG {
                    row.long_visits += 1;
                }
            }
        }
        row.raw_spelling_b += perm.spelling.len();
        let (_, s0, dups) = repack_perm_long_dedup(perm, RepackMode::S0Unpacked, 4, 0.90);
        let (_, s1, _) = repack_perm_long_dedup(perm, RepackMode::S1Contain, 4, 0.90);
        let (_, s2_4, _) = repack_perm_long_dedup(perm, RepackMode::S2MatchtigSize, 4, 0.90);
        let (_, s2_2, _) = repack_perm_long_dedup(perm, RepackMode::S2MatchtigSize, 2, 0.90);
        let (_, s3, _) = repack_perm_long_dedup(perm, RepackMode::S3HotColdLocal, 4, 0.90);
        row.exact_dup_b += dups;
        row.live_words += s0.num_words;
        row.s0_unpacked_b += s0.payload_bytes;
        row.s1_contain_b += s1.payload_bytes;
        row.s1_contained_words += s1.contained_words;
        row.s2_ov4_b += s2_4.payload_bytes;
        row.s2_ov4_merges += s2_4.overlap_merges;
        row.s2_ov2_b += s2_2.payload_bytes;
        row.s2_ov2_merges += s2_2.overlap_merges;
        row.s3_hot90_ov4_b += s3.payload_bytes;
        row.s3_hot_words += s3.hot_words;
        row.s3_hot_bytes += s3.hot_payload_bytes;
    };

    for blk in blocks {
        // R1: Open^1(16)
        let (p16, _) = kern.build_perm(
            &blk.records,
            blk.n,
            blk.orig_ptr,
            16,
            DagMode::Standard,
            &mut scratch_out,
        );
        accum_open(&mut r1, &p16);
        let (p16_td, m16_td) = kern.build_perm(
            &blk.records,
            blk.n,
            blk.orig_ptr,
            16,
            DagMode::TopDown,
            &mut scratch_out,
        );
        r1.s5a_dag_b += p16_td.spelling.len();
        r1.s5a_hits += m16_td.counts.dag_inherit_hits;
        r1.s5a_saved_b += m16_td.counts.dag_inherit_bytes;
        let (p16_hot, m16_hot) = kern.build_perm(
            &blk.records,
            blk.n,
            blk.orig_ptr,
            16,
            DagMode::TopDownHot,
            &mut scratch_out,
        );
        r1.s5b_dag_b += p16_hot.spelling.len();
        r1.s5b_hits += m16_hot.counts.dag_inherit_hits;
        r1.s5b_saved_b += m16_hot.counts.dag_inherit_bytes;
        r1.s5c_dag_b += p16_hot.spelling.len();

        // R2a: Open^1(4)
        let (p4, _) = kern.build_perm(
            &blk.records,
            blk.n,
            blk.orig_ptr,
            4,
            DagMode::Standard,
            &mut scratch_out,
        );
        accum_open(&mut r2a, &p4);
        let (p4_td, m4_td) = kern.build_perm(
            &blk.records,
            blk.n,
            blk.orig_ptr,
            4,
            DagMode::TopDown,
            &mut scratch_out,
        );
        r2a.s5a_dag_b += p4_td.spelling.len();
        r2a.s5a_hits += m4_td.counts.dag_inherit_hits;
        r2a.s5a_saved_b += m4_td.counts.dag_inherit_bytes;
        let (p4_hot, m4_hot) = kern.build_perm(
            &blk.records,
            blk.n,
            blk.orig_ptr,
            4,
            DagMode::TopDownHot,
            &mut scratch_out,
        );
        r2a.s5b_dag_b += p4_hot.spelling.len();
        r2a.s5b_hits += m4_hot.counts.dag_inherit_hits;
        r2a.s5b_saved_b += m4_hot.counts.dag_inherit_bytes;
        r2a.s5c_dag_b += p4_hot.spelling.len();

        // R2b: Open^2(16, 4)
        let mut p2 = LabelledPerm::default();
        l2s.contract(&p16, 4, 16, &mut p2);
        accum_open(&mut r2b, &p2);
        r2b.s5a_dag_b = r2b.raw_spelling_b;
        r2b.s5b_dag_b = r2b.raw_spelling_b;
        r2b.s5c_dag_b = r2b.raw_spelling_b;

        // R3: top_3gram_flat_c32
        construct_v5h_with_order(
            &blk.records,
            blk.n,
            blk.orig_ptr,
            true,
            V5MatOrder::BandOrder,
            &mut v5s,
            &mut rep,
        )
        .expect("v5h band");
        r3.total_visits += rep.edges.len() as u64;
        r3.long_visits += rep.edges.len() as u64;
        r3.raw_spelling_b += rep.spelling.len().saturating_sub(INLINE32);
        let (_, s0, dups) = repack_flat_span_map(&rep, RepackMode::S0Unpacked, 4, 0.90);
        let (_, s1, _) = repack_flat_span_map(&rep, RepackMode::S1Contain, 4, 0.90);
        let (_, s2_4, _) = repack_flat_span_map(&rep, RepackMode::S2MatchtigSize, 4, 0.90);
        let (_, s2_2, _) = repack_flat_span_map(&rep, RepackMode::S2MatchtigSize, 2, 0.90);
        let (_, s3, _) = repack_flat_span_map(&rep, RepackMode::S3HotColdLocal, 4, 0.90);
        r3.exact_dup_b += dups;
        r3.live_words += s0.num_words;
        r3.s0_unpacked_b += s0.payload_bytes;
        r3.s1_contain_b += s1.payload_bytes;
        r3.s1_contained_words += s1.contained_words;
        r3.s2_ov4_b += s2_4.payload_bytes;
        r3.s2_ov4_merges += s2_4.overlap_merges;
        r3.s2_ov2_b += s2_2.payload_bytes;
        r3.s2_ov2_merges += s2_2.overlap_merges;
        r3.s3_hot90_ov4_b += s3.payload_bytes;
        r3.s3_hot_words += s3.hot_words;
        r3.s3_hot_bytes += s3.hot_payload_bytes;

        construct_v5h_with_order(
            &blk.records,
            blk.n,
            blk.orig_ptr,
            true,
            V5MatOrder::TopDown,
            &mut v5s,
            &mut rep,
        )
        .expect("v5h td");
        r3.s5a_dag_b += rep.spelling.len().saturating_sub(INLINE32);
        r3.s5a_hits += v5s.dag_inherit_hits;
        r3.s5a_saved_b += v5s.dag_inherit_bytes;

        construct_v5h_with_order(
            &blk.records,
            blk.n,
            blk.orig_ptr,
            true,
            V5MatOrder::TopDownShortMemo,
            &mut v5s,
            &mut rep,
        )
        .expect("v5h sm");
        r3.s5b_dag_b += rep.spelling.len().saturating_sub(INLINE32);
        r3.s5b_hits += v5s.dag_inherit_hits;
        r3.s5b_saved_b += v5s.dag_inherit_bytes;

        construct_v5h_with_order(
            &blk.records,
            blk.n,
            blk.orig_ptr,
            true,
            V5MatOrder::TopDownHot,
            &mut v5s,
            &mut rep,
        )
        .expect("v5h hot");
        r3.s5c_dag_b += rep.spelling.len().saturating_sub(INLINE32);
    }

    let rows = [r1, r2a, r2b, r3];
    let mut tsv = String::from(
        "regime\tblocks\ttotal_visits\tlong_visits\tlive_words\traw_spelling_B\texact_dup_B\ts0_unpacked_B\ts1_contain_B\ts1_ratio\ts1_contained_words\ts2_ov4_B\ts2_ov4_ratio\ts2_ov4_merges\ts2_ov2_B\ts2_ov2_ratio\ts3_hot90_ov4_B\ts3_ratio\ts3_hot_words\ts3_hot_kib_blk\ts5a_dag_B\ts5a_vs_raw\ts5a_hits\ts5a_saved_B\ts5b_dag_B\ts5b_vs_raw\ts5b_hits\ts5c_dag_B\ts5c_vs_raw\n",
    );
    println!(
        "=== Q1 Structural Overlap & Containment Census ({split}, {} blocks) ===",
        blocks.len()
    );
    for row in &rows {
        let s0 = row.s0_unpacked_b.max(1) as f64;
        let raw = row.raw_spelling_b.max(1) as f64;
        let blks = row.blocks as f64;
        println!(
            "{:<15} vis={:>8} long_vis={:>8} ({:>5.1}%) words={:>7} raw={:>6.1}K/b s0_dedup={:>6.1}K/b | S1_cont={:.4}x ({:>6.1}K/b) S2_ov4={:.4}x ({:>6.1}K/b) S2_ov2={:.4}x ({:>6.1}K/b) S3_hot90={:.4}x (hot={:>5.1}K/b) | S5a_dag={:.4}x S5b={:.4}x S5c={:.4}x",
            row.regime,
            row.total_visits,
            row.long_visits,
            100.0 * row.long_visits as f64 / row.total_visits.max(1) as f64,
            row.live_words,
            row.raw_spelling_b as f64 / 1024.0 / blks,
            row.s0_unpacked_b as f64 / 1024.0 / blks,
            row.s1_contain_b as f64 / s0,
            row.s1_contain_b as f64 / 1024.0 / blks,
            row.s2_ov4_b as f64 / s0,
            row.s2_ov4_b as f64 / 1024.0 / blks,
            row.s2_ov2_b as f64 / s0,
            row.s2_ov2_b as f64 / 1024.0 / blks,
            row.s3_hot90_ov4_b as f64 / s0,
            row.s3_hot_bytes as f64 / 1024.0 / blks,
            row.s5a_dag_b as f64 / raw,
            row.s5b_dag_b as f64 / raw,
            row.s5c_dag_b as f64 / raw,
        );
        tsv.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.6}\t{}\t{}\t{:.6}\t{}\t{}\t{:.6}\t{}\t{:.6}\t{}\t{:.3}\t{}\t{:.6}\t{}\t{}\t{}\t{:.6}\t{}\t{}\t{:.6}\n",
            row.regime,
            row.blocks,
            row.total_visits,
            row.long_visits,
            row.live_words,
            row.raw_spelling_b,
            row.exact_dup_b,
            row.s0_unpacked_b,
            row.s1_contain_b,
            row.s1_contain_b as f64 / s0,
            row.s1_contained_words,
            row.s2_ov4_b,
            row.s2_ov4_b as f64 / s0,
            row.s2_ov4_merges,
            row.s2_ov2_b,
            row.s2_ov2_b as f64 / s0,
            row.s3_hot90_ov4_b,
            row.s3_hot90_ov4_b as f64 / s0,
            row.s3_hot_words,
            row.s3_hot_bytes as f64 / 1024.0 / blks,
            row.s5a_dag_b,
            row.s5a_dag_b as f64 / raw,
            row.s5a_hits,
            row.s5a_saved_b,
            row.s5b_dag_b,
            row.s5b_dag_b as f64 / raw,
            row.s5b_hits,
            row.s5c_dag_b,
            row.s5c_dag_b as f64 / raw,
        ));
    }
    if let Some(parent) = Path::new(out_tsv).parent() {
        fs::create_dir_all(parent).ok();
    }
    fs::write(out_tsv, tsv).expect("write census tsv");
}

fn evict_l3(buf: &mut [u8]) {
    let mut acc = 0u8;
    for chunk in buf.chunks_mut(64) {
        chunk[0] = chunk[0].wrapping_add(1);
        acc ^= chunk[0];
    }
    std::hint::black_box(acc);
}

fn median_f64(vals: &[f64]) -> f64 {
    let mut s = vals.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap());
    s[s.len() / 2]
}

fn minmax_f64(vals: &[f64]) -> (f64, f64) {
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for &v in vals {
        if v < lo {
            lo = v;
        }
        if v > hi {
            hi = v;
        }
    }
    (lo, hi)
}

/// Stage 2/3 paired rotating interleaved benchmark (`Q2` oracle consumers + `Q3` paid online).
fn cmd_bench(wikidata_path: &str, split: &str, cache: &str, rounds: usize, out_tsv: &str) {
    let cold = match cache {
        "warm" => false,
        "cold64m" => true,
        _ => panic!("cache must be warm or cold64m"),
    };
    let all = load_open_blocks(wikidata_path);
    let blocks = match split {
        "train" => &all[..117],
        "heldout" => &all[117..],
        _ => panic!("split must be train or heldout"),
    };

    println!(
        "Preparing prebuilt structures for {split} ({} blocks, cache={cache}, rounds={rounds})...",
        blocks.len()
    );
    let mut kern = Kernel::default();
    let mut l2s = Level2Scratch::default();
    let mut v5s = V5OptScratch::default();
    let mut scratch_out = Vec::new();

    // Prebuild per-block permutations for Q2 oracle consumer benchmarks.
    let modes = [
        ("S0_unpacked", RepackMode::S0Unpacked),
        ("S1_contain", RepackMode::S1Contain),
        ("S2_matchtig", RepackMode::S2MatchtigSize),
        ("S3_hotcold", RepackMode::S3HotColdLocal),
        ("S4_hotonly", RepackMode::S4HotOnly),
    ];

    let mut r1_perms: Vec<Vec<LabelledPerm>> = vec![Vec::with_capacity(blocks.len()); modes.len()];
    let mut r2a_perms: Vec<Vec<LabelledPerm>> = vec![Vec::with_capacity(blocks.len()); modes.len()];
    let mut r2b_perms: Vec<Vec<LabelledPerm>> = vec![Vec::with_capacity(blocks.len()); modes.len()];
    let mut r3_maps: Vec<Vec<FlatSpanMap>> = (0..modes.len())
        .map(|_| Vec::with_capacity(blocks.len()))
        .collect();

    for blk in blocks {
        let (p16, _) = kern.build_perm(
            &blk.records,
            blk.n,
            blk.orig_ptr,
            16,
            DagMode::Standard,
            &mut scratch_out,
        );
        let (p4, _) = kern.build_perm(
            &blk.records,
            blk.n,
            blk.orig_ptr,
            4,
            DagMode::Standard,
            &mut scratch_out,
        );
        let mut p2 = LabelledPerm::default();
        l2s.contract(&p16, 4, 16, &mut p2);
        let mut rep = FlatSpanMap::default();
        construct_v5h_with_order(
            &blk.records,
            blk.n,
            blk.orig_ptr,
            true,
            V5MatOrder::BandOrder,
            &mut v5s,
            &mut rep,
        )
        .expect("v5h prep");
        for (mi, &(_, rm)) in modes.iter().enumerate() {
            let (rp16, _, _) = repack_perm_long_dedup(&p16, rm, 4, 0.90);
            r1_perms[mi].push(rp16);
            let (rp4, _, _) = repack_perm_long_dedup(&p4, rm, 4, 0.90);
            r2a_perms[mi].push(rp4);
            let (rp2, _, _) = repack_perm_long_dedup(&p2, rm, 4, 0.90);
            r2b_perms[mi].push(rp2);
            let (rrep, _, _) = repack_flat_span_map(&rep, rm, 4, 0.90);
            r3_maps[mi].push(rrep);
        }
    }

    let mut evict_buf = if cold {
        vec![0u8; 64 * 1024 * 1024]
    } else {
        Vec::new()
    };
    let mut clock = ThreadCpuClock::new();
    let mut walk_arena = WalkArena::default();
    let mut out = Vec::with_capacity(900_016);
    let mut rep_tmp = FlatSpanMap::default();

    let mut tsv = String::from(
        "panel\tarm\trepeat\tcpu_ms\twall_ms\tmat_wall_ms\te_wall_ms\tspelling_B\tpeak_scratch_B\n",
    );

    // Helper: run rotating interleaved Q2 oracle consumer panel for Open 4-lane regimes.
    let mut run_open_oracle_panel = |panel: &str, perms_by_mode: &mut [Vec<LabelledPerm>]| {
        let n_arms = modes.len();
        let mut cpu_samples: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); n_arms];
        let mut wall_samples: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); n_arms];
        let spell_b: Vec<usize> = perms_by_mode
            .iter()
            .map(|v| v.iter().map(|p| p.spelling.len()).sum())
            .collect();

        // Warmup 1 pass on S0.
        for (bi, blk) in blocks.iter().enumerate() {
            out.clear();
            walk_perm_4lane(&mut perms_by_mode[0][bi], blk.n, &mut walk_arena, &mut out);
            std::hint::black_box(out.len());
        }

        for r in 0..rounds {
            for step in 0..n_arms {
                let arm = (r + step) % n_arms;
                if cold {
                    evict_l3(&mut evict_buf);
                }
                let c0 = clock.read_ns();
                let w0 = Instant::now();
                let mut checksum = 0usize;
                for (bi, blk) in blocks.iter().enumerate() {
                    out.clear();
                    walk_perm_4lane(
                        &mut perms_by_mode[arm][bi],
                        blk.n,
                        &mut walk_arena,
                        &mut out,
                    );
                    checksum = checksum.wrapping_add(out.len() ^ usize::from(out[0]));
                }
                let w_ms = w0.elapsed().as_nanos() as f64 / 1e6;
                let c_ms = clock.read_ns().saturating_sub(c0) as f64 / 1e6;
                std::hint::black_box(checksum);
                cpu_samples[arm].push(c_ms);
                wall_samples[arm].push(w_ms);
                tsv.push_str(&format!(
                    "{panel}\t{}\t{r}\t{c_ms:.4}\t{w_ms:.4}\t0.0000\t{w_ms:.4}\t{}\t0\n",
                    modes[arm].0, spell_b[arm]
                ));
            }
        }
        let c0_med = median_f64(&cpu_samples[0]);
        let (c0_lo, c0_hi) = minmax_f64(&cpu_samples[0]);
        let spread = c0_hi / c0_lo.max(1e-9);
        println!(
            "\n--- Panel {panel} (cache={cache}, c0_spread={spread:.4} {}) ---",
            if spread <= 1.25 { "VALID" } else { "VOID" }
        );
        for arm in 0..n_arms {
            let cm = median_f64(&cpu_samples[arm]);
            let (clo, chi) = minmax_f64(&cpu_samples[arm]);
            let wm = median_f64(&wall_samples[arm]);
            let zo = chi < c0_lo || clo > c0_hi;
            println!(
                "  {:<14} cpu={:>7.2} ms [{:>6.2}..{:>6.2}] ({:.4}x zo={:<5}) wall={:>7.2} ms spell={:>7.1} KiB/b",
                modes[arm].0,
                cm,
                clo,
                chi,
                cm / c0_med.max(1e-9),
                zo,
                wm,
                spell_b[arm] as f64 / 1024.0 / blocks.len() as f64
            );
        }
    };

    run_open_oracle_panel("Q2_R1_open16", &mut r1_perms);
    run_open_oracle_panel("Q2_R2a_open4", &mut r2a_perms);
    run_open_oracle_panel("Q2_R2b_open2_16_4", &mut r2b_perms);

    // Q2_R3_top3gram: 1-lane 32B-chunk consumer.
    {
        let panel = "Q2_R3_top3gram";
        let n_arms = modes.len();
        let mut cpu_samples: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); n_arms];
        let mut wall_samples: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); n_arms];
        let spell_b: Vec<usize> = r3_maps
            .iter()
            .map(|v| v.iter().map(|m| m.spelling.len()).sum())
            .collect();
        for map in &r3_maps[0] {
            out.clear();
            consume_flat_c32_1lane(map, &mut out);
            std::hint::black_box(out.len());
        }
        for r in 0..rounds {
            for step in 0..n_arms {
                let arm = (r + step) % n_arms;
                if cold {
                    evict_l3(&mut evict_buf);
                }
                let c0 = clock.read_ns();
                let w0 = Instant::now();
                let mut checksum = 0usize;
                for map in &r3_maps[arm] {
                    out.clear();
                    consume_flat_c32_1lane(map, &mut out);
                    checksum = checksum.wrapping_add(out.len() ^ usize::from(out[0]));
                }
                let w_ms = w0.elapsed().as_nanos() as f64 / 1e6;
                let c_ms = clock.read_ns().saturating_sub(c0) as f64 / 1e6;
                std::hint::black_box(checksum);
                cpu_samples[arm].push(c_ms);
                wall_samples[arm].push(w_ms);
                tsv.push_str(&format!(
                    "{panel}\t{}\t{r}\t{c_ms:.4}\t{w_ms:.4}\t0.0000\t{w_ms:.4}\t{}\t0\n",
                    modes[arm].0, spell_b[arm]
                ));
            }
        }
        let c0_med = median_f64(&cpu_samples[0]);
        let (c0_lo, c0_hi) = minmax_f64(&cpu_samples[0]);
        let spread = c0_hi / c0_lo.max(1e-9);
        println!(
            "\n--- Panel {panel} (cache={cache}, c0_spread={spread:.4} {}) ---",
            if spread <= 1.25 { "VALID" } else { "VOID" }
        );
        for arm in 0..n_arms {
            let cm = median_f64(&cpu_samples[arm]);
            let (clo, chi) = minmax_f64(&cpu_samples[arm]);
            let wm = median_f64(&wall_samples[arm]);
            let zo = chi < c0_lo || clo > c0_hi;
            println!(
                "  {:<14} cpu={:>7.2} ms [{:>6.2}..{:>6.2}] ({:.4}x zo={:<5}) wall={:>7.2} ms spell={:>7.1} KiB/b",
                modes[arm].0,
                cm,
                clo,
                chi,
                cm / c0_med.max(1e-9),
                zo,
                wm,
                spell_b[arm] as f64 / 1024.0 / blocks.len() as f64
            );
        }
    }

    // Q3a: Paid Open^1(16) and Open^1(4) (`S0_std` vs `S5_topdown` vs `S5b_topdown_hot`).
    for &(panel, limit) in &[("Q3_R1_open16_paid", 16u32), ("Q3_R2a_open4_paid", 4u32)] {
        let arms = [
            ("S0_std", DagMode::Standard),
            ("S5a_topdown", DagMode::TopDown),
            ("S5b_topdown_hot", DagMode::TopDownHot),
        ];
        let mut cpu_samples: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];
        let mut wall_samples: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];
        let mut spell_totals = [0usize; 3];
        let sel = Selection::Uniform {
            limit,
            fast_wide_outq: false,
        };
        for r in 0..rounds {
            for step in 0..arms.len() {
                let arm = (r + step) % arms.len();
                if cold {
                    evict_l3(&mut evict_buf);
                }
                kern.set_dag_mode(arms[arm].1);
                let c0 = clock.read_ns();
                let w0 = Instant::now();
                let mut sp = 0usize;
                let mut checksum = 0usize;
                for blk in blocks {
                    out.clear();
                    let bm = kern.run_policy(&blk.records, blk.n, blk.orig_ptr, &sel, &mut out);
                    sp += bm.spelling_bytes;
                    checksum = checksum.wrapping_add(out.len() ^ usize::from(out[0]));
                }
                let w_ms = w0.elapsed().as_nanos() as f64 / 1e6;
                let c_ms = clock.read_ns().saturating_sub(c0) as f64 / 1e6;
                std::hint::black_box(checksum);
                spell_totals[arm] = sp;
                cpu_samples[arm].push(c_ms);
                wall_samples[arm].push(w_ms);
                tsv.push_str(&format!(
                    "{panel}\t{}\t{r}\t{c_ms:.4}\t{w_ms:.4}\t0.0000\t0.0000\t{sp}\t0\n",
                    arms[arm].0
                ));
            }
        }
        let c0_med = median_f64(&cpu_samples[0]);
        let (c0_lo, c0_hi) = minmax_f64(&cpu_samples[0]);
        let spread = c0_hi / c0_lo.max(1e-9);
        println!(
            "\n--- Panel {panel} (cache={cache}, c0_spread={spread:.4} {}) ---",
            if spread <= 1.25 { "VALID" } else { "VOID" }
        );
        for arm in 0..arms.len() {
            let cm = median_f64(&cpu_samples[arm]);
            let (clo, chi) = minmax_f64(&cpu_samples[arm]);
            let wm = median_f64(&wall_samples[arm]);
            let zo = chi < c0_lo || clo > c0_hi;
            println!(
                "  {:<16} cpu={:>7.2} ms [{:>6.2}..{:>6.2}] ({:.4}x zo={:<5}) wall={:>7.2} ms spell={:>7.1} KiB/b",
                arms[arm].0,
                cm,
                clo,
                chi,
                cm / c0_med.max(1e-9),
                zo,
                wm,
                spell_totals[arm] as f64 / 1024.0 / blocks.len() as f64
            );
        }
    }

    // Q3b: Paid R3 `top_3gram_flat_c32` (`v5h_s0` vs `v5h_s5a_td` vs `v5h_s5b_sm` vs `v5h_s5c_hot`).
    {
        let panel = "Q3_R3_top3gram_paid";
        let arms = [
            ("v5h_s0_band", V5MatOrder::BandOrder),
            ("v5h_s5a_td", V5MatOrder::TopDown),
            ("v5h_s5b_td_sm", V5MatOrder::TopDownShortMemo),
            ("v5h_s5c_td_hot", V5MatOrder::TopDownHot),
        ];
        let mut ce_cpu: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];
        let mut c_cpu_v: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];
        let mut e_cpu_v: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];
        let mut spell_totals = [0usize; 4];
        let mut pk_scratch = [0usize; 4];

        for r in 0..rounds {
            for step in 0..arms.len() {
                let arm = (r + step) % arms.len();
                if cold {
                    evict_l3(&mut evict_buf);
                }
                let c0 = clock.read_ns();
                let w0 = Instant::now();
                let mut c_ns_sum = 0u64;
                let mut e_ns_sum = 0u64;
                let mut sp = 0usize;
                let mut pk_sum = 0usize;
                let mut checksum = 0usize;
                for blk in blocks {
                    let tc0 = clock.read_ns();
                    let st = construct_v5h_with_order(
                        &blk.records,
                        blk.n,
                        blk.orig_ptr,
                        true,
                        arms[arm].1,
                        &mut v5s,
                        &mut rep_tmp,
                    )
                    .expect("v5h paid");
                    let tc1 = clock.read_ns();
                    c_ns_sum += tc1.saturating_sub(tc0);
                    sp += rep_tmp.spelling.len();
                    pk_sum += st.peak_scratch_bytes;
                    out.clear();
                    consume_flat_c32_1lane(&rep_tmp, &mut out);
                    let tc2 = clock.read_ns();
                    e_ns_sum += tc2.saturating_sub(tc1);
                    checksum = checksum.wrapping_add(out.len() ^ usize::from(out[0]));
                }
                let w_ms = w0.elapsed().as_nanos() as f64 / 1e6;
                let c_ms = clock.read_ns().saturating_sub(c0) as f64 / 1e6;
                let cc_ms = c_ns_sum as f64 / 1e6;
                let ec_ms = e_ns_sum as f64 / 1e6;
                std::hint::black_box(checksum);
                spell_totals[arm] = sp;
                pk_scratch[arm] = pk_sum / blocks.len();
                ce_cpu[arm].push(c_ms);
                c_cpu_v[arm].push(cc_ms);
                e_cpu_v[arm].push(ec_ms);
                tsv.push_str(&format!(
                    "{panel}\t{}\t{r}\t{c_ms:.4}\t{w_ms:.4}\t{cc_ms:.4}\t{ec_ms:.4}\t{sp}\t{}\n",
                    arms[arm].0, pk_scratch[arm]
                ));
            }
        }
        let c0_med = median_f64(&ce_cpu[0]);
        let (c0_lo, c0_hi) = minmax_f64(&ce_cpu[0]);
        let spread = c0_hi / c0_lo.max(1e-9);
        let cc0_med = median_f64(&c_cpu_v[0]);
        let ec0_med = median_f64(&e_cpu_v[0]);
        println!(
            "\n--- Panel {panel} (cache={cache}, c0_spread={spread:.4} {}) ---",
            if spread <= 1.25 { "VALID" } else { "VOID" }
        );
        for arm in 0..arms.len() {
            let cm = median_f64(&ce_cpu[arm]);
            let (clo, chi) = minmax_f64(&ce_cpu[arm]);
            let ccm = median_f64(&c_cpu_v[arm]);
            let ecm = median_f64(&e_cpu_v[arm]);
            let zo = chi < c0_lo || clo > c0_hi;
            println!(
                "  {:<16} CE_cpu={:>7.2} ms [{:>6.2}..{:>6.2}] ({:.4}x zo={:<5}) C_cpu={:>6.2} ({:.4}x) E_cpu={:>5.2} ({:.4}x) spell={:>6.1}K/b pk={:>6.1}K",
                arms[arm].0,
                cm,
                clo,
                chi,
                cm / c0_med.max(1e-9),
                zo,
                ccm,
                ccm / cc0_med.max(1e-9),
                ecm,
                ecm / ec0_med.max(1e-9),
                spell_totals[arm] as f64 / 1024.0 / blocks.len() as f64,
                pk_scratch[arm] as f64 / 1024.0
            );
        }
    }

    if let Some(parent) = Path::new(out_tsv).parent() {
        fs::create_dir_all(parent).ok();
    }
    fs::write(out_tsv, tsv).expect("write bench tsv");
}

#[inline(never)]
fn cg_walk_open_target(
    perms: &mut [LabelledPerm],
    ns: &[usize],
    arena: &mut WalkArena,
    out: &mut Vec<u8>,
) -> usize {
    let mut sum = 0usize;
    for (p, &n) in perms.iter_mut().zip(ns.iter()) {
        out.clear();
        walk_perm_4lane(p, n, arena, out);
        sum = sum.wrapping_add(out.len() ^ usize::from(out[0]));
    }
    sum
}

#[inline(never)]
fn cg_walk_top3_target(maps: &[FlatSpanMap], out: &mut Vec<u8>) -> usize {
    let mut sum = 0usize;
    for m in maps {
        out.clear();
        consume_flat_c32_1lane(m, out);
        sum = sum.wrapping_add(out.len() ^ usize::from(out[0]));
    }
    sum
}

/// Deterministic Valgrind Callgrind target for exact i9-10900K L1d/L2/L3 cache dissection.
fn cmd_callgrind(wikidata_path: &str, regime: &str, arm: &str, start_blk: usize, end_blk: usize) {
    let all = load_open_blocks(wikidata_path);
    let blocks = &all[start_blk..end_blk.min(all.len())];
    let mode = match arm {
        "S0" => RepackMode::S0Unpacked,
        "S1" => RepackMode::S1Contain,
        "S2" => RepackMode::S2MatchtigSize,
        "S3" => RepackMode::S3HotColdLocal,
        "S4" => RepackMode::S4HotOnly,
        _ => panic!("arm must be S0..S4"),
    };
    let mut kern = Kernel::default();
    let mut l2s = Level2Scratch::default();
    let mut v5s = V5OptScratch::default();
    let mut scratch_out = Vec::new();
    let mut out = Vec::with_capacity(900_016);
    let mut arena = WalkArena::default();

    match regime {
        "R1_open16" | "R2a_open4" | "R2b_open2" => {
            let mut perms = Vec::with_capacity(blocks.len());
            let mut ns = Vec::with_capacity(blocks.len());
            for blk in blocks {
                let p = match regime {
                    "R1_open16" => {
                        kern.build_perm(
                            &blk.records,
                            blk.n,
                            blk.orig_ptr,
                            16,
                            DagMode::Standard,
                            &mut scratch_out,
                        )
                        .0
                    }
                    "R2a_open4" => {
                        kern.build_perm(
                            &blk.records,
                            blk.n,
                            blk.orig_ptr,
                            4,
                            DagMode::Standard,
                            &mut scratch_out,
                        )
                        .0
                    }
                    "R2b_open2" => {
                        let p16 = kern
                            .build_perm(
                                &blk.records,
                                blk.n,
                                blk.orig_ptr,
                                16,
                                DagMode::Standard,
                                &mut scratch_out,
                            )
                            .0;
                        let mut p2 = LabelledPerm::default();
                        l2s.contract(&p16, 4, 16, &mut p2);
                        p2
                    }
                    _ => unreachable!(),
                };
                let (rp, _, _) = repack_perm_long_dedup(&p, mode, 4, 0.90);
                perms.push(rp);
                ns.push(blk.n);
            }
            let sum = cg_walk_open_target(&mut perms, &ns, &mut arena, &mut out);
            println!("cg {regime} {arm} blks={start_blk}..{end_blk} sum={sum}");
        }
        "R3_top3gram" => {
            let mut maps = Vec::with_capacity(blocks.len());
            for blk in blocks {
                let mut rep = FlatSpanMap::default();
                construct_v5h_with_order(
                    &blk.records,
                    blk.n,
                    blk.orig_ptr,
                    true,
                    V5MatOrder::BandOrder,
                    &mut v5s,
                    &mut rep,
                )
                .expect("v5h cg");
                let (rrep, _, _) = repack_flat_span_map(&rep, mode, 4, 0.90);
                maps.push(rrep);
            }
            let sum = cg_walk_top3_target(&maps, &mut out);
            println!("cg {regime} {arm} blks={start_blk}..{end_blk} sum={sum}");
        }
        _ => panic!("unknown regime {regime}"),
    }
}

/// Exact (zero hash-probe cap) prefix vs suffix containment anatomy across all 4 regimes.
fn cmd_anatomy(wikidata_path: &str, split: &str, out_tsv: &str) {
    let all = load_open_blocks(wikidata_path);
    let blocks = match split {
        "train" => &all[..117],
        "heldout" => &all[117..],
        _ => panic!("split must be train or heldout"),
    };
    let mut kern = Kernel::default();
    let mut l2s = Level2Scratch::default();
    let mut v5s = V5OptScratch::default();
    let mut scratch_out = Vec::new();
    let mut rep = FlatSpanMap::default();

    #[derive(Default)]
    struct AnatRow {
        regime: &'static str,
        words: usize,
        unpacked_b: usize,
        prefix_words: usize,
        prefix_b: usize,
        suffix_words: usize,
        suffix_b: usize,
    }

    let exact_pref_suf = |unique: &[&[u8]], row: &mut AnatRow| {
        row.words += unique.len();
        row.unpacked_b += unique.iter().map(|w| w.len()).sum::<usize>();
        if unique.len() < 2 {
            return;
        }
        // Exact proper-prefix containment via lexicographic sort:
        // `w[i]` is a proper prefix of some distinct word iff it is a proper prefix of `w[i+1]`.
        let mut lex: Vec<&[u8]> = unique.to_vec();
        lex.sort_unstable();
        for i in 0..lex.len() - 1 {
            if lex[i + 1].starts_with(lex[i]) {
                row.prefix_words += 1;
                row.prefix_b += lex[i].len();
            }
        }
        // Exact proper-suffix containment via reversed lexicographic sort.
        let mut rev: Vec<Vec<u8>> = unique
            .iter()
            .map(|w| w.iter().copied().rev().collect())
            .collect();
        rev.sort_unstable();
        for i in 0..rev.len() - 1 {
            if rev[i + 1].starts_with(&rev[i]) {
                row.suffix_words += 1;
                row.suffix_b += rev[i].len();
            }
        }
    };

    let extract_open_unique = |perm: &LabelledPerm| -> Vec<Vec<u8>> {
        let dict_len = perm.lens.len();
        let mut freqs = vec![0u64; dict_len];
        let m = perm.m as usize;
        if perm.wide {
            for &c in &perm.extra[..m] {
                freqs[c as usize] += 1;
            }
        } else {
            for &e in &perm.edges[..m] {
                freqs[(e >> perm.bits) as usize] += 1;
            }
        }
        let mut seen: HashMap<&[u8], ()> = HashMap::new();
        let mut out = Vec::new();
        for (code, &freq) in freqs.iter().enumerate().take(dict_len) {
            if perm.lens[code] == open::open2::LONG && freq > 0 {
                let (s, e) = open::open2::long_bounds(&perm.inline16[code]);
                let w = &perm.spelling[s..e];
                if seen.insert(w, ()).is_none() {
                    out.push(w.to_vec());
                }
            }
        }
        out
    };

    let mut r1 = AnatRow {
        regime: "R1_open16",
        ..Default::default()
    };
    let mut r2a = AnatRow {
        regime: "R2a_open4",
        ..Default::default()
    };
    let mut r2b = AnatRow {
        regime: "R2b_open2_16_4",
        ..Default::default()
    };
    let mut r3 = AnatRow {
        regime: "R3_top3gram",
        ..Default::default()
    };

    for blk in blocks {
        let (p16, _) = kern.build_perm(
            &blk.records,
            blk.n,
            blk.orig_ptr,
            16,
            DagMode::Standard,
            &mut scratch_out,
        );
        let u1 = extract_open_unique(&p16);
        let s1: Vec<&[u8]> = u1.iter().map(|v| v.as_slice()).collect();
        exact_pref_suf(&s1, &mut r1);

        let (p4, _) = kern.build_perm(
            &blk.records,
            blk.n,
            blk.orig_ptr,
            4,
            DagMode::Standard,
            &mut scratch_out,
        );
        let u2a = extract_open_unique(&p4);
        let s2a: Vec<&[u8]> = u2a.iter().map(|v| v.as_slice()).collect();
        exact_pref_suf(&s2a, &mut r2a);

        let mut p2 = LabelledPerm::default();
        l2s.contract(&p16, 4, 16, &mut p2);
        let u2b = extract_open_unique(&p2);
        let s2b: Vec<&[u8]> = u2b.iter().map(|v| v.as_slice()).collect();
        exact_pref_suf(&s2b, &mut r2b);

        construct_v5h_with_order(
            &blk.records,
            blk.n,
            blk.orig_ptr,
            true,
            V5MatOrder::BandOrder,
            &mut v5s,
            &mut rep,
        )
        .expect("v5h anat");
        let nw = rep.spans.len();
        let mut freqs = vec![0u64; nw];
        if rep.extra.is_empty() {
            for &e in &rep.edges {
                freqs[(e >> rep.bits) as usize] += 1;
            }
        } else {
            for &c in &rep.extra {
                freqs[c as usize] += 1;
            }
        }
        let mut seen: HashMap<&[u8], ()> = HashMap::new();
        let mut u3: Vec<&[u8]> = Vec::new();
        for (code, &freq) in freqs.iter().enumerate().take(nw) {
            if freq > 0 {
                let sp = rep.spans[code];
                let len = (sp >> 32) as usize;
                let st = sp as u32 as usize;
                let w = &rep.spelling[st..st + len];
                if seen.insert(w, ()).is_none() {
                    u3.push(w);
                }
            }
        }
        exact_pref_suf(&u3, &mut r3);
    }

    let mut tsv = String::from("regime\twords\tunpacked_B\texact_prefix_words\texact_prefix_B\tprefix_frac\texact_suffix_words\texact_suffix_B\tsuffix_frac\n");
    println!(
        "=== Exact Zero-Probe-Cap Prefix/Suffix Containment Anatomy ({split}, {} blocks) ===",
        blocks.len()
    );
    for row in &[r1, r2a, r2b, r3] {
        let u = row.unpacked_b.max(1) as f64;
        let pf = row.prefix_b as f64 / u;
        let sf = row.suffix_b as f64 / u;
        println!(
            "{:<15} words={:>7} unpacked={:>8} B | exact_prefix={:>6}w ({:>6.2}%) exact_suffix={:>6}w ({:>6.2}%)",
            row.regime,
            row.words,
            row.unpacked_b,
            row.prefix_words,
            100.0 * pf,
            row.suffix_words,
            100.0 * sf,
        );
        tsv.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\t{:.6}\t{}\t{}\t{:.6}\n",
            row.regime,
            row.words,
            row.unpacked_b,
            row.prefix_words,
            row.prefix_b,
            pf,
            row.suffix_words,
            row.suffix_b,
            sf
        ));
    }
    if let Some(parent) = Path::new(out_tsv).parent() {
        fs::create_dir_all(parent).ok();
    }
    fs::write(out_tsv, tsv).expect("write anatomy tsv");
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage:");
        eprintln!("  overlap-packed-flat-spelling build-wikidata <win_dir> <out_bz2>");
        eprintln!("  overlap-packed-flat-spelling verify <wikidata.bz2>");
        eprintln!("  overlap-packed-flat-spelling census <wikidata.bz2> <train|heldout> <out_tsv>");
        eprintln!(
            "  overlap-packed-flat-spelling anatomy <wikidata.bz2> <train|heldout> <out_tsv>"
        );
        eprintln!("  overlap-packed-flat-spelling bench <wikidata.bz2> <train|heldout> <warm|cold64m> <rounds> <out_tsv>");
        eprintln!("  overlap-packed-flat-spelling callgrind <wikidata.bz2> <regime> <S0..S4> <start_blk> <end_blk>");
        std::process::exit(1);
    }
    match args[1].as_str() {
        "build-wikidata" => cmd_build_wikidata(&args[2], &args[3]),
        "verify" => cmd_verify(&args[2]),
        "census" => cmd_census(&args[2], &args[3], &args[4]),
        "anatomy" => cmd_anatomy(&args[2], &args[3], &args[4]),
        "bench" => {
            let rounds: usize = args[5].parse().expect("rounds");
            cmd_bench(&args[2], &args[3], &args[4], rounds, &args[6]);
        }
        "callgrind" => {
            let s: usize = args[5].parse().expect("start_blk");
            let e: usize = args[6].parse().expect("end_blk");
            cmd_callgrind(&args[2], &args[3], &args[4], s, e);
        }
        other => panic!("unknown command: {other}"),
    }
}
