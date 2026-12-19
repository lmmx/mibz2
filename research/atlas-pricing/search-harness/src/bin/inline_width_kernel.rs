#![forbid(unsafe_code)]
//! Small micro-kernel screen for Candidate Family 5: widening Open's inline word slot
//! from INLINE=16 to INLINE=32 (1x 32B AVX2 copy) and INLINE=64 (2x 32B AVX2 copies),
//! measuring exact 233-block counts, L1/L2 dictionary cache misses, seal bytes, and
//! 15-round rotated interleaved timing of both `seal` and `spell` on all 233 Open Wikidata blocks.

#[path = "../open_core.rs"]
mod open_core;

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use open_core::{
    long_word, maximal, open_cap, Cap, First, OpenCore, Pass, Queues, Spill, INLINE, LONG,
    PROD_LIMIT,
};
use std::hint::black_box;
use std::time::Instant;

struct OpenBlock {
    n: usize,
    tour_codes: Vec<u16>,
    words: Vec<Vec<u8>>, // 0..256 literals + dictionary words
}

fn records_of(l: &[u8]) -> Vec<u16> {
    let mut recs: Vec<u16> = Vec::with_capacity(l.len() / 4 + 16);
    for &b in l {
        if let Some(rec) = recs.last_mut() {
            if (*rec >> 8) as u8 == b && (*rec & 255) < 127 {
                *rec += 1;
                continue;
            }
        }
        recs.push((u16::from(b) << 8) | 1);
    }
    recs
}

fn load_233_blocks(path: &str) -> Vec<OpenBlock> {
    let data = std::fs::read(path).expect("read bz2");
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut probe_out = Vec::new();
    let mut probe_spill = Spill::default();
    let mut probe_edges = Vec::new();
    let mut core = OpenCore::default();
    let mut out = Vec::new();
    let mut res = Vec::new();

    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
        let n = ll.len();
        let p = b.orig_ptr;
        let records = records_of(&ll);
        let admitted = if let Some(cap) = open_cap(records.len(), n, p, false) {
            if cap == Cap::NONE {
                true
            } else {
                probe_out.resize(n + INLINE, 0);
                let mut pass = Pass {
                    queues: Queues::new(&mut probe_out[..], &mut probe_spill, cap.m),
                    edges: &mut probe_edges,
                    ns: 0,
                    cap_strips: cap.strips,
                    f: First::default(),
                };
                maximal(&records, |c, pos, width| {
                    pass.take::<false>(c, pos, width, p, PROD_LIMIT);
                });
                pass.f.m <= cap.m && pass.ns <= cap.strips
            }
        } else {
            false
        };
        if admitted {
            let (_, _, f, heads, cursors) =
                core.run_a6a_a6b_outq(&records, n as u32, p, PROD_LIMIT, &mut out);
            let m = f.m as usize;
            let (bits, wide) = core.wire_forward_outq(m, &heads, &cursors, &out);
            assert!(!wide);
            let mask = (1u32 << bits) - 1;
            let mut tour_codes = Vec::with_capacity(m);
            let mut cur = f.mark as usize;
            for _ in 0..m {
                let e = core.edges[cur];
                tour_codes.push((e >> bits) as u16);
                cur = (e & mask) as usize;
            }
            assert_eq!(cur, f.mark as usize);
            let mut words = Vec::with_capacity(core.lens.len());
            for c in 0..core.lens.len() {
                let l = core.lens[c];
                if l == LONG {
                    words.push(long_word(&core.inline16[c], &core.spelling).to_vec());
                } else {
                    words.push(core.inline16[c][..usize::from(l)].to_vec());
                }
            }
            res.push(OpenBlock {
                n,
                tour_codes,
                words,
            });
        }
        syms = b.syms;
    }
    res
}

struct Dict<const W: usize> {
    slots: Vec<[u8; W]>,
    lens: Vec<u8>,
    spelling: Vec<u8>,
    long_codes: usize,
    long_visits: usize,
}

impl<const W: usize> Dict<W> {
    fn build(blk: &OpenBlock) -> Self {
        let nc = blk.words.len();
        let mut slots = vec![[0u8; W]; nc];
        let mut lens = vec![0u8; nc];
        let mut spelling = Vec::new();
        let mut long_codes = 0usize;
        for (c, w) in blk.words.iter().enumerate() {
            if w.len() <= W {
                slots[c][..w.len()].copy_from_slice(w);
                lens[c] = w.len() as u8;
            } else {
                let start = spelling.len() as u32;
                spelling.extend_from_slice(w);
                let end = spelling.len() as u32;
                slots[c][..4].copy_from_slice(&start.to_le_bytes());
                slots[c][4..8].copy_from_slice(&end.to_le_bytes());
                lens[c] = LONG;
                long_codes += 1;
            }
        }
        let mut long_visits = 0usize;
        for &code in &blk.tour_codes {
            if lens[code as usize] == LONG {
                long_visits += 1;
            }
        }
        Self {
            slots,
            lens,
            spelling,
            long_codes,
            long_visits,
        }
    }

    #[inline(never)]
    fn spell_1x(&self, tour: &[u16], out: &mut [u8]) -> usize {
        let mut at = 0usize;
        let slots = &self.slots;
        let lens = &self.lens;
        let spelling = &self.spelling;
        for &code in tour {
            let c = usize::from(code);
            let l = lens[c];
            if l != LONG {
                out[at..at + W].copy_from_slice(&slots[c]);
                at += usize::from(l);
            } else {
                let s = u32::from_le_bytes(slots[c][..4].try_into().unwrap()) as usize;
                let e = u32::from_le_bytes(slots[c][4..8].try_into().unwrap()) as usize;
                let w = &spelling[s..e];
                out[at..at + w.len()].copy_from_slice(w);
                at += w.len();
            }
        }
        at
    }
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

fn sim_dict_cache<const W: usize>(blks: &[OpenBlock], dicts: &[Dict<W>]) -> (f64, f64, usize, usize, usize) {
    let mut l1 = SetAssocLru::<64, 8>::new();
    let mut l2 = SetAssocLru::<1024, 4>::new();
    let mut total_hops = 0u64;
    let mut l1_miss = 0u64;
    let mut l2_miss = 0u64;
    let mut tot_slot_bytes = 0usize;
    let mut tot_spell_bytes = 0usize;
    let mut tot_long_visits = 0usize;
    for (b, d) in blks.iter().zip(dicts.iter()) {
        l1.reset();
        l2.reset();
        tot_slot_bytes += d.slots.len() * W;
        tot_spell_bytes += d.spelling.len();
        tot_long_visits += d.long_visits;
        for &code in &b.tour_codes {
            total_hops += 1;
            let addr = (code as usize) * W;
            let line = (addr >> 6) as u32;
            if !l1.access(line) {
                l1_miss += 1;
                if !l2.access(line) {
                    l2_miss += 1;
                }
            }
        }
    }
    (
        l1_miss as f64 / total_hops as f64,
        l2_miss as f64 / total_hops as f64,
        tot_slot_bytes,
        tot_spell_bytes,
        tot_long_visits,
    )
}

fn main() {
    let corpus = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "corpora/wikidata.bz2".to_string());
    let blks = load_233_blocks(&corpus);
    assert_eq!(blks.len(), 233);

    // Build dicts and time seal (5 rounds)
    let mut d16: Vec<Dict<16>> = Vec::new();
    let mut d32: Vec<Dict<32>> = Vec::new();
    let mut d64: Vec<Dict<64>> = Vec::new();

    let mut seal16 = Vec::new();
    let mut seal32 = Vec::new();
    let mut seal64 = Vec::new();
    for _ in 0..5 {
        let t = Instant::now();
        d16 = blks.iter().map(Dict::<16>::build).collect();
        seal16.push(t.elapsed().as_secs_f64() * 1000.0);
        let t = Instant::now();
        d32 = blks.iter().map(Dict::<32>::build).collect();
        seal32.push(t.elapsed().as_secs_f64() * 1000.0);
        let t = Instant::now();
        d64 = blks.iter().map(Dict::<64>::build).collect();
        seal64.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    seal16.sort_by(|a, b| a.partial_cmp(b).unwrap());
    seal32.sort_by(|a, b| a.partial_cmp(b).unwrap());
    seal64.sort_by(|a, b| a.partial_cmp(b).unwrap());

    // Verify 233/233 byte-exactness
    let mut out16 = vec![0u8; 900_000 + 64];
    let mut out32 = vec![0u8; 900_000 + 64];
    let mut out64 = vec![0u8; 900_000 + 64];
    for i in 0..blks.len() {
        let n16 = d16[i].spell_1x(&blks[i].tour_codes, &mut out16);
        let n32 = d32[i].spell_1x(&blks[i].tour_codes, &mut out32);
        let n64 = d64[i].spell_1x(&blks[i].tour_codes, &mut out64);
        assert_eq!(n16, blks[i].n);
        assert_eq!(n32, blks[i].n);
        assert_eq!(n64, blks[i].n);
        assert_eq!(&out16[..n16], &out32[..n32]);
        assert_eq!(&out16[..n16], &out64[..n64]);
    }
    eprintln!("Exactness: 233/233 blocks byte-exact across INLINE=16, 32, 64!");

    // Cache stats
    let (l1_16, l2_16, sb16, sp16, lv16) = sim_dict_cache(&blks, &d16);
    let (l1_32, l2_32, sb32, sp32, lv32) = sim_dict_cache(&blks, &d32);
    let (l1_64, l2_64, sb64, sp64, lv64) = sim_dict_cache(&blks, &d64);

    // 15 interleaved rotated rounds of spelling across all 233 blocks
    let mut t16 = Vec::new();
    let mut t32 = Vec::new();
    let mut t64 = Vec::new();
    let mut acc = 0usize;
    for r in 0..15 {
        let order = [r % 3, (r + 1) % 3, (r + 2) % 3];
        for arm in order {
            match arm {
                0 => {
                    let t = Instant::now();
                    for i in 0..blks.len() {
                        acc ^= d16[i].spell_1x(&blks[i].tour_codes, &mut out16);
                    }
                    t16.push(t.elapsed().as_secs_f64() * 1000.0);
                }
                1 => {
                    let t = Instant::now();
                    for i in 0..blks.len() {
                        acc ^= d32[i].spell_1x(&blks[i].tour_codes, &mut out32);
                    }
                    t32.push(t.elapsed().as_secs_f64() * 1000.0);
                }
                _ => {
                    let t = Instant::now();
                    for i in 0..blks.len() {
                        acc ^= d64[i].spell_1x(&blks[i].tour_codes, &mut out64);
                    }
                    t64.push(t.elapsed().as_secs_f64() * 1000.0);
                }
            }
        }
    }
    black_box(acc);
    t16.sort_by(|a, b| a.partial_cmp(b).unwrap());
    t32.sort_by(|a, b| a.partial_cmp(b).unwrap());
    t64.sort_by(|a, b| a.partial_cmp(b).unwrap());

    let lc16: usize = d16.iter().map(|d| d.long_codes).sum();
    let lc32: usize = d32.iter().map(|d| d.long_codes).sum();
    let lc64: usize = d64.iter().map(|d| d.long_codes).sum();

    println!("arm\tlong_codes\tlong_visits\tslots_MB\tspelling_MB\ttotal_dict_MB\tdict_L1_miss\tdict_L2_miss\tvm_seal_ms\tvm_spell_med_ms\tratio_vs_16");
    println!(
        "INLINE16\t{lc16}\t{lv16}\t{:.2}\t{:.2}\t{:.2}\t{:.4}\t{:.4}\t{:.2}\t{:.2}\t1.000",
        sb16 as f64 / 1e6, sp16 as f64 / 1e6, (sb16 + sp16) as f64 / 1e6, l1_16, l2_16, seal16[2], t16[7]
    );
    println!(
        "INLINE32\t{lc32}\t{lv32}\t{:.2}\t{:.2}\t{:.2}\t{:.4}\t{:.4}\t{:.2}\t{:.2}\t{:.3}",
        sb32 as f64 / 1e6, sp32 as f64 / 1e6, (sb32 + sp32) as f64 / 1e6, l1_32, l2_32, seal32[2], t32[7], t32[7] / t16[7]
    );
    println!(
        "INLINE64\t{lc64}\t{lv64}\t{:.2}\t{:.2}\t{:.2}\t{:.4}\t{:.4}\t{:.2}\t{:.2}\t{:.3}",
        sb64 as f64 / 1e6, sp64 as f64 / 1e6, (sb64 + sp64) as f64 / 1e6, l1_64, l2_64, seal64[2], t64[7], t64[7] / t16[7]
    );
}
