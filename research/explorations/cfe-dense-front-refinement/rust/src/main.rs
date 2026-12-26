//! Real-corpus differential verifier and geometry auditor across the four pinned corpora:
//! `wikidata.bz2`, `cargo.bz2`, `librustc_driver.bz2`, and `text.bz2`.
//!
//! Usage: `cargo run --release -- [CORPUS_DIR]` (defaults to `/home/antigravity/shared-corpora`)

use cfe_dense_front_twin::{run_twin, shipped_cap_class, dense_class};
use cfe_kern::{dense::Dense, differ, Control, Front};
use mibz2::cfe::{Stage, Syms};
use std::path::Path;

#[derive(Default, Debug)]
struct CorpusReport {
    name: &'static str,
    blocks: usize,
    shipped_taken: usize,
    dense_taken: usize,
    twin_taken: usize,
    refused_both: usize,
    declined_alone: usize,
    taken_alone: usize,
    mismatches: usize,
    total_literals: u64,
    total_deep_ranks: u64,
    total_strips: u64,
    split_strip_blocks: usize,
    rerun_batch_blocks: usize,
    epoch_crossings: usize,
    class_ambiguous_blocks: usize,
    dense_chunks_sum: u64,
    outq_chunks_sum: u64,
    max_dense_chunk_overhead: usize,
    max_run_digits: usize,
    dmg_same: usize,
    dmg_refused_both: usize,
    dmg_declined_alone_ooa: usize,
    dmg_declined_alone_other: usize,
    dmg_taken_alone_admits: usize,
    dmg_taken_alone_other: usize,
    dmg_mismatches: usize,
}

fn find_block_bits(data: &[u8]) -> (u32, Vec<u64>) {
    assert!(data.len() >= 4 && &data[..3] == b"BZh");
    let level = u32::from(data[3] - b'0');
    let mut stage = Stage::default();
    let mut bit = 32u64;
    let mut bits = Vec::new();
    while bit + 48 <= (data.len() as u64) * 8 {
        let (res, next_bit) = stage.read(data, bit, level);
        match res {
            Some(Ok(syms)) => {
                bits.push(bit);
                stage.give(syms);
                bit = next_bit;
            }
            None => {
                bit = (next_bit + 7) & !7;
                if bit + 32 <= (data.len() as u64) * 8
                    && data.get((bit / 8) as usize..(bit / 8) as usize + 3) == Some(b"BZh")
                {
                    bit += 32;
                } else {
                    break;
                }
            }
            Some(Err(e)) => panic!("unexpected decode error at bit {bit}: {e}"),
        }
    }
    (level, bits)
}

fn mutate_syms(s: &Syms, seed: &mut u64) -> Syms {
    let mut rng = || {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        *seed
    };
    let mut bytes = s.bytes().to_vec();
    let mut seq = *s.seq();
    let eob = s.eob();
    let mut p = s.orig_ptr();
    let mode = rng() % 6;
    if !bytes.is_empty() {
        match mode {
            0 => {
                // Flip a random symbol to another valid value (avoid u8 truncation when eob == 256)
                let i = (rng() as usize) % bytes.len();
                let lim = usize::from(eob).min(256).max(1);
                bytes[i] = ((rng() as usize) % lim) as u8;
            }
            1 => {
                // Inject an out-of-alphabet symbol when eob < 256
                let i = (rng() as usize) % bytes.len();
                bytes[i] = if eob < 256 { eob as u8 } else { 0 };
            }
            2 => {
                // Turn a literal into RUNA/RUNB (creates longer runs / strips)
                let i = (rng() as usize) % bytes.len();
                bytes[i] = (rng() & 1) as u8;
            }
            3 => {
                // Move orig_ptr to edge / out of range
                p = match rng() % 4 {
                    0 => 0,
                    1 => 65_535,
                    2 => 65_536,
                    _ => s.max_len() as u32 + 1,
                };
            }
            4 => {
                // Truncate tail slightly
                let cut = ((rng() as usize) % 64).min(bytes.len() - 1);
                bytes.truncate(bytes.len() - cut);
            }
            _ => {
                // Duplicate an entry in seq (tests admits rejection) or swap two
                let a = (rng() as usize) % (usize::from(eob) - 1).max(1);
                let b = (rng() as usize) % (usize::from(eob) - 1).max(1);
                if rng() & 1 == 0 {
                    seq.swap(a, b);
                } else {
                    seq[b] = seq[a];
                }
            }
        }
    }
    Syms::new(bytes, seq, eob, p, s.max_len())
}

fn check_corpus(dir: &Path, file: &'static str, name: &'static str, dmg_per_block: usize) -> CorpusReport {
    let path = dir.join(file);
    let data = std::fs::read(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let (level, bits) = find_block_bits(&data);
    let mut rep = CorpusReport {
        name,
        blocks: bits.len(),
        ..Default::default()
    };
    let mut stage = Stage::default();
    let mut shipped = Control::default();
    let mut dense = Dense::default();
    let mut seed = 0xD1B5_4A32_D192_ED03u64 ^ (bits.len() as u64);

    for (bi, &bit) in bits.iter().enumerate() {
        let (res, _) = stage.read(&data, bit, level);
        let syms = match res {
            Some(Ok(s)) => s,
            other => panic!("{name} block {bi}: expected Ok, got {:?}", other.map(|r| r.err())),
        };
        let ok_s = shipped.front(&syms);
        let ok_d = dense.front(&syms);
        let (tw, st) = run_twin(&syms, true);
        let ok_t = tw.is_some();

        rep.shipped_taken += usize::from(ok_s);
        rep.dense_taken += usize::from(ok_d);
        rep.twin_taken += usize::from(ok_t);

        match (ok_s, ok_d) {
            (true, true) => {
                let cs = shipped.canon();
                let cd = dense.canon();
                let ct = tw.as_ref().expect("twin must accept when shipped accepts");
                if differ(&cs, &cd).is_some() || differ(&cs, ct).is_some() {
                    rep.mismatches += 1;
                    eprintln!("MISMATCH {name} block {bi}: d={:?} t={:?}", differ(&cs, &cd), differ(&cs, ct));
                }
                let mapped = match dense_class(cs.runs, cs.n) {
                    1 => 1,
                    2 => 2,
                    _ => 0,
                };
                assert_eq!(mapped, shipped_cap_class(cs.runs, cs.n, syms.orig_ptr()));

                rep.total_literals += st.literals as u64;
                rep.total_deep_ranks += st.deep_ranks as u64;
                rep.total_strips += st.strips as u64;
                rep.split_strip_blocks += usize::from(st.split_strip_at_p);
                rep.rerun_batch_blocks += usize::from(st.rerun_batch);
                rep.epoch_crossings += st.epoch_crossings;
                rep.class_ambiguous_blocks += usize::from(st.dense_class_ambiguous);
                rep.dense_chunks_sum += st.dense_chunks_used as u64;
                rep.outq_chunks_sum += st.outq_chunks_used as u64;
                rep.max_dense_chunk_overhead = rep
                    .max_dense_chunk_overhead
                    .max(st.dense_chunks_used.saturating_sub(st.outq_chunks_used));
                rep.max_run_digits = rep.max_run_digits.max(st.max_run_digits);
            }
            (false, false) => rep.refused_both += 1,
            (true, false) => rep.declined_alone += 1,
            (false, true) => {
                rep.taken_alone += 1;
                let dc = dense.canon();
                println!(
                    "  NOTE   take_alone {name} block {bi}: syms={} max_len={} n={} m={} runs={} eob={} pos256={} admits={}",
                    syms.bytes().len(), syms.max_len(), dc.n, dc.m, dc.runs, syms.eob(), syms.pos256().len(), syms.admits()
                );
            }
        }

        // Damaged copies (sampled evenly for very large files)
        let take_dmg = if bits.len() <= 500 || bi % 4 == 0 {
            dmg_per_block
        } else {
            0
        };
        for _ in 0..take_dmg {
            let mut_s = mutate_syms(&syms, &mut seed);
            let ds = shipped.front(&mut_s);
            let dd = dense.front(&mut_s);
            let admits_ok = mut_s.admits();
            let ooa = mut_s.alphabet() < 256
                && mut_s.bytes().iter().any(|&x| usize::from(x) >= mut_s.alphabet());
            match (ds, dd) {
                (true, true) => {
                    if differ(&shipped.canon(), &dense.canon()).is_some() {
                        rep.dmg_mismatches += 1;
                    } else {
                        rep.dmg_same += 1;
                    }
                }
                (false, false) => rep.dmg_refused_both += 1,
                (true, false) => {
                    if ooa {
                        rep.dmg_declined_alone_ooa += 1;
                    } else {
                        rep.dmg_declined_alone_other += 1;
                    }
                }
                (false, true) => {
                    // Check whether guarded Dense (`admits && dense.front`) agrees with Shipped
                    if !admits_ok {
                        rep.dmg_taken_alone_admits += 1;
                    } else {
                        rep.dmg_taken_alone_other += 1;
                    }
                }
            }
        }

        stage.give(syms);
    }
    rep
}

fn main() {
    let dir_arg = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "/home/antigravity/shared-corpora".into());
    let dir = Path::new(&dir_arg);
    println!("=== Dense-Front Refinement Corpus Audit ({}) ===", dir.display());
    let corpora = [
        ("wikidata.bz2", "wikidata", 16),
        ("cargo.bz2", "cargo", 16),
        ("librustc_driver.bz2", "librustc_driver", 8),
        ("text.bz2", "text", 16),
    ];
    for (file, name, dmg) in corpora {
        let r = check_corpus(dir, file, name, dmg);
        let mean_lit = if r.dense_taken > 0 { r.total_literals as f64 / r.dense_taken as f64 } else { 0.0 };
        let mean_deep = if r.dense_taken > 0 { r.total_deep_ranks as f64 / r.dense_taken as f64 } else { 0.0 };
        let mean_strips = if r.dense_taken > 0 { r.total_strips as f64 / r.dense_taken as f64 } else { 0.0 };
        let mean_dch = if r.dense_taken > 0 { r.dense_chunks_sum as f64 / r.dense_taken as f64 } else { 0.0 };
        let mean_och = if r.dense_taken > 0 { r.outq_chunks_sum as f64 / r.dense_taken as f64 } else { 0.0 };
        println!(
            "CORPUS {:15} blocks={:4} shipped={:3} dense={:3} twin={:3} ref_both={:3} decl_alone={} take_alone={} mism={}",
            r.name, r.blocks, r.shipped_taken, r.dense_taken, r.twin_taken,
            r.refused_both, r.declined_alone, r.taken_alone, r.mismatches
        );
        println!(
            "  GEOM   mean_lit={:.1} mean_deep={:.1} mean_strips={:.1} split_p={} rerun={} ep_cross={} class_ambig={} max_digits={}",
            mean_lit, mean_deep, mean_strips, r.split_strip_blocks, r.rerun_batch_blocks,
            r.epoch_crossings, r.class_ambiguous_blocks, r.max_run_digits
        );
        println!(
            "  CHUNKS dense_mean={:.2} outq_mean={:.2} delta_mean={:+.2} ({:+.2} KiB/blk) max_delta={} (+{} KiB)",
            mean_dch, mean_och, mean_dch - mean_och, (mean_dch - mean_och) * 2.0,
            r.max_dense_chunk_overhead, r.max_dense_chunk_overhead * 2
        );
        println!(
            "  DMG    same={} ref_both={} decl_ooa={} decl_other={} take_admits={} take_other={} mism={}",
            r.dmg_same, r.dmg_refused_both, r.dmg_declined_alone_ooa,
            r.dmg_declined_alone_other, r.dmg_taken_alone_admits, r.dmg_taken_alone_other, r.dmg_mismatches
        );
    }
}
