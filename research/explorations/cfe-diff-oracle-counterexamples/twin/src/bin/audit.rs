//! Full differential oracle & census runner across the pinned corpora in `/home/antigravity/shared-corpora/`.
//!
//! Checks:
//! 1. `lanes::Decoder<Quick>` (`one`, `two` in BOTH orders, `three`) vs `mibz2::cfe::Stage::read`
//! 2. `prices/J-join.md` pairing policy (pair full block with next full block; pass over tiny ones)
//! 3. `tables::fast::Maker` (`Wide`, `Lean`, `Flip`) vs `mibz2::cfe::Table` across every block table
//! 4. `kern::dense::Dense` (and `Dense::plainly()`) vs `mibz2::cfe::Shipped` on every block
//! 5. Systematic bit-flip damaged-copy sweeps (header, selectors, lengths, payload) in both pair orders

use cfe_diff_oracle_twin::{
    check_dense_vs_shipped, check_lane_one, check_lane_two, check_table_set, flip_bit, Rng,
};
use cfe_kern::{dense::Dense, differ as canon_differ, Front};
use cfe_lanes::{differ as lane_differ, Block as LaneBlock, Decoder as LaneDecoder};
use cfe_tables::fast::Maker;
use cfe_tables_with_lanes::Quick;
use mibz2::cfe::Stage;
use std::path::Path;

fn run_corpus(name: &str, path: &Path, damage_samples: usize) {
    let data = std::fs::read(path).unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
    let level = u32::from(data[3] - b'0');
    let blocks = cfe_diff_oracle_twin::scan_blocks_streams(&data);
    let full_bits: Vec<(u32, u64)> = blocks.iter().filter(|&&(_, _, full)| full).map(|&(l, b, _)| (l, b)).collect();
    let tiny_bits: Vec<(u32, u64)> = blocks.iter().filter(|&&(_, _, full)| !full).map(|&(l, b, _)| (l, b)).collect();

    let mut dec = LaneDecoder::<Quick>::default();
    let mut stage = Stage::default();
    let mut maker = Maker::new().expect("AVX2+BMI1+BMI2+LZCNT");
    let mut ship_front = mibz2::cfe::Shipped::default();
    let mut dense = Dense::default();
    let mut dense_plain = Dense::plainly();

    let mut lane_mismatches = 0usize;
    let mut lane_fallbacks = 0usize;
    let mut exits_looked = 0u64;
    let mut exits_guard = 0u64;
    let mut exits_split = 0u64;
    let mut exits_careful = 0u64;

    let mut table_count = 0usize;
    let mut table_mismatches = 0usize;
    let mut table_oversub = 0usize;
    let mut table_wide_full = 0usize;
    let mut table_flip_full = 0usize;
    let mut table_max_flip_cells = 0u32;
    let mut table_max_wide_cells = 0u32;

    let mut admits_true = 0usize;
    let mut ship_front_ok = 0usize;
    let mut dense_ok = 0usize;
    let mut dense_plain_ok = 0usize;
    let mut dense_only = 0usize;
    let mut ship_only = 0usize;
    let mut front_mismatches = 0usize;
    let mut plain_mismatches = 0usize;
    let mut total_syms = 0u64;
    let mut total_pos256 = 0u64;
    let mut blocks_with_pos256 = 0usize;
    let mut max_len_under_64k = 0usize;

    // 1. Single-block lanes + tables + dense front
    for (bidx, &(blevel, bit, _full)) in blocks.iter().enumerate() {
        let mut blk = LaneBlock::default();
        dec.one(&data, bit, blevel, &mut blk);
        if blk.shipped.is_some() {
            lane_fallbacks += 1;
        }
        exits_looked += blk.exits.looked;
        exits_guard += blk.exits.guard;
        exits_split += blk.exits.split;
        exits_careful += blk.exits.careful;

        let want = stage.read(&data, bit, blevel);
        if let Some(diff) = lane_differ(&blk, &want) {
            eprintln!("LANE MISMATCH {name} blk={bidx} bit={bit}: {diff}");
            lane_mismatches += 1;
        }

        if let Some(Ok(syms)) = want.0 {
            total_syms += syms.bytes().len() as u64;
            if !syms.pos256().is_empty() {
                blocks_with_pos256 += 1;
                total_pos256 += syms.pos256().len() as u64;
            }
            if syms.max_len() < 65_536 {
                max_len_under_64k += 1;
            }
            let adm = syms.admits();
            if adm {
                admits_true += 1;
            }
            let s_ok = ship_front.front(&syms);
            let d_ok = dense.front(&syms);
            if s_ok {
                ship_front_ok += 1;
            }
            if d_ok {
                dense_ok += 1;
            }
            if d_ok && !s_ok {
                let c = dense.canon();
                println!(
                    "  [DENSE_ONLY] {name} blk={bidx} bit={bit} admits={adm} syms={} eob={} max_len={} n={} m={} runs={} strips={} orig_ptr={}",
                    syms.bytes().len(),
                    syms.eob(),
                    syms.max_len(),
                    c.n,
                    c.m,
                    c.runs,
                    c.strips.len() / 3,
                    syms.orig_ptr()
                );
                dense_only += 1;
            }
            if s_ok && !d_ok {
                let c = ship_front.canon();
                println!(
                    "  [SHIP_ONLY] {name} blk={bidx} bit={bit} admits={adm} syms={} eob={} max_len={} n={} m={} runs={} strips={} orig_ptr={}",
                    syms.bytes().len(),
                    syms.eob(),
                    syms.max_len(),
                    c.n,
                    c.m,
                    c.runs,
                    c.strips.len() / 3,
                    syms.orig_ptr()
                );
                ship_only += 1;
            }
            if s_ok && d_ok {
                if let Some(diff) = canon_differ(&ship_front.canon(), &dense.canon()) {
                    eprintln!("FRONT MISMATCH {name} blk={bidx} bit={bit}: {diff}");
                    front_mismatches += 1;
                }
            }
            if adm {
                let p_ok = dense_plain.front(&syms);
                if p_ok {
                    dense_plain_ok += 1;
                }
                if s_ok && p_ok {
                    if let Some(diff) = canon_differ(&ship_front.canon(), &dense_plain.canon()) {
                        eprintln!("PLAIN FRONT MISMATCH {name} blk={bidx} bit={bit}: {diff}");
                        plain_mismatches += 1;
                    }
                }
            }
            stage.give(syms);
        }

        // Real code-length tables across all three layouts (checked after loop via `cfe::bz::blocks`)
    }
    let bz_blocks = cfe::bz::blocks(&data);
    for hdr in &bz_blocks {
        let bit = hdr.start_bit as u64;
        for lens in &hdr.lens {
            table_count += 1;
            match check_table_set(lens, &mut maker) {
                Ok((oversub, w_cells, f_cells)) => {
                    if oversub {
                        table_oversub += 1;
                    }
                    if w_cells >= 1024 {
                        table_wide_full += 1;
                    }
                    if f_cells >= 4288 {
                        table_flip_full += 1;
                    }
                    table_max_wide_cells = table_max_wide_cells.max(w_cells);
                    table_max_flip_cells = table_max_flip_cells.max(f_cells);
                }
                Err(e) => {
                    eprintln!("TABLE MISMATCH {name} bit={bit}: {e}");
                    table_mismatches += 1;
                }
            }
        }
    }

    // 2. Pair policy from `prices/J-join.md`: pair full blocks with next full block, BOTH orders
    let mut pair_mismatches = 0usize;
    let mut pairs_checked = 0usize;
    for w in full_bits.chunks(2) {
        if let [(l0, b0), (l1, b1)] = *w {
            if l0 == l1 {
                let (d0, d1) = check_lane_two(&mut dec, &mut stage, [&data, &data], [b0, b1], l0);
                if d0.is_some() || d1.is_some() {
                    eprintln!("PAIR FWD MISMATCH {name} ({b0},{b1}): {d0:?} {d1:?}");
                    pair_mismatches += 1;
                }
                let (d0, d1) = check_lane_two(&mut dec, &mut stage, [&data, &data], [b1, b0], l0);
                if d0.is_some() || d1.is_some() {
                    eprintln!("PAIR REV MISMATCH {name} ({b1},{b0}): {d0:?} {d1:?}");
                    pair_mismatches += 1;
                }
                pairs_checked += 1;
            }
        } else if let [(l0, b0)] = *w {
            if let Some(d0) = check_lane_one(&mut dec, &mut stage, &data, b0, l0) {
                eprintln!("PAIR TAIL MISMATCH {name} {b0}: {d0}");
                pair_mismatches += 1;
            }
        }
    }

    // 3. Triple lane spot-checks across full + tiny mixes
    let mut triple_mismatches = 0usize;
    let mut triples_checked = 0usize;
    for w in blocks.chunks(3) {
        if w.len() == 3 && w[0].0 == w[1].0 && w[1].0 == w[2].0 {
            let l = w[0].0;
            let bits = [w[0].1, w[1].1, w[2].1];
            let mut outs = [LaneBlock::default(), LaneBlock::default(), LaneBlock::default()];
            dec.three([&data, &data, &data], bits, l, &mut outs);
            for k in 0..3 {
                let want = stage.read(&data, bits[k], l);
                if let Some(d) = lane_differ(&outs[k], &want) {
                    eprintln!("TRIPLE MISMATCH {name} {bits:?} k={k}: {d}");
                    triple_mismatches += 1;
                }
                if let Some(Ok(s)) = want.0 {
                    stage.give(s);
                }
            }
            triples_checked += 1;
        }
    }

    // 4. Systematic bit-flip damaged-copy sweep (single bit flips across header, selectors, lengths, payload)
    let mut rng = Rng(0x2026_1226_CAFE_0001 ^ (name.len() as u64));
    let mut dmg_lane_checked = 0usize;
    let mut dmg_lane_mismatches = 0usize;
    let mut dmg_pair_mismatches = 0usize;
    let mut dmg_front_checked = 0usize;
    let mut dmg_front_ship_only = 0usize;
    let mut dmg_front_dense_only = 0usize;
    let mut dmg_front_mismatches = 0usize;

    let (sample_lvl, sample_bit) = full_bits[0];
    let next_bit = full_bits.get(1).map(|&(_, b)| b).unwrap_or(sample_bit);
    let end_bit = blocks
        .iter()
        .position(|&(_, b, _)| b == sample_bit)
        .and_then(|idx| blocks.get(idx + 1).map(|&(_, b, _)| b))
        .unwrap_or(data.len() as u64 * 8);
    let span = end_bit.saturating_sub(sample_bit).max(1);

    for i in 0..damage_samples {
        let offset = if i < 200 {
            // Focus densely on header/selector/code-length region
            i as u64
        } else {
            rng.below(span)
        };
        let dmg = flip_bit(&data, sample_bit + offset);
        if let Some(d) = check_lane_one(&mut dec, &mut stage, &dmg, sample_bit, sample_lvl) {
            eprintln!("DMG LANE MISMATCH {name} off={offset}: {d}");
            dmg_lane_mismatches += 1;
        }
        // Test (good, damaged) and (damaged, good) in `two`
        if i % 8 == 0 {
            let (d0, d1) = check_lane_two(&mut dec, &mut stage, [&data, &dmg], [next_bit, sample_bit], sample_lvl);
            if d0.is_some() || d1.is_some() {
                eprintln!("DMG PAIR (good,bad) MISMATCH {name} off={offset}: {d0:?} {d1:?}");
                dmg_pair_mismatches += 1;
            }
            let (d0, d1) = check_lane_two(&mut dec, &mut stage, [&dmg, &data], [sample_bit, next_bit], sample_lvl);
            if d0.is_some() || d1.is_some() {
                eprintln!("DMG PAIR (bad,good) MISMATCH {name} off={offset}: {d0:?} {d1:?}");
                dmg_pair_mismatches += 1;
            }
        }
        dmg_lane_checked += 1;

        // If damaged block still decodes symbols, check `dense` vs `shipped`
        let (sr, _) = stage.read(&dmg, sample_bit, sample_lvl);
        if let Some(Ok(syms)) = sr {
            dmg_front_checked += 1;
            let (s_ok, d_ok, diff) = check_dense_vs_shipped(&syms);
            if s_ok && !d_ok {
                dmg_front_ship_only += 1;
            }
            if d_ok && !s_ok {
                dmg_front_dense_only += 1;
            }
            if let Some(df) = diff {
                eprintln!("DMG FRONT MISMATCH {name} off={offset}: {df}");
                dmg_front_mismatches += 1;
            }
            stage.give(syms);
        }
    }

    println!("=== Corpus: {name} (level {level}, {} bytes) ===", data.len());
    println!(
        "  blocks: {} total ({} full, {} tiny), max_len<64k: {}, total_syms: {}, blocks_with_pos256: {} (count {})",
        blocks.len(),
        full_bits.len(),
        tiny_bits.len(),
        max_len_under_64k,
        total_syms,
        blocks_with_pos256,
        total_pos256
    );
    println!(
        "  lanes one: mismatches={lane_mismatches}, fallbacks={lane_fallbacks}, exits=(looked={exits_looked}, guard={exits_guard}, split={exits_split}, careful={exits_careful})"
    );
    println!("  lanes two (J-join full pairs, both orders): pairs={pairs_checked}, mismatches={pair_mismatches}");
    println!("  lanes three (mixed full/tiny): triples={triples_checked}, mismatches={triple_mismatches}");
    println!(
        "  tables (Wide/Lean/Flip): checked={table_count}, mismatches={table_mismatches}, oversub={table_oversub}, wide_sat={table_wide_full} (max {table_max_wide_cells}), flip_sat={table_flip_full} (max {table_max_flip_cells})"
    );
    println!(
        "  front (Dense vs Shipped): admits={admits_true}, ship_ok={ship_front_ok}, dense_ok={dense_ok}, dense_plain_ok={dense_plain_ok}, ship_only={ship_only}, dense_only={dense_only}, mismatches={front_mismatches}, plain_mismatches={plain_mismatches}"
    );
    println!(
        "  damaged bit-flips: checked={dmg_lane_checked}, lane_mismatches={dmg_lane_mismatches}, pair_mismatches={dmg_pair_mismatches}, front_checked={dmg_front_checked}, front_ship_only={dmg_front_ship_only}, front_dense_only={dmg_front_dense_only}, front_mismatches={dmg_front_mismatches}"
    );
}

fn main() {
    let base = Path::new("/home/antigravity/shared-corpora");
    let corpora = [
        ("wikidata.bz2", 2000usize),
        ("cargo.bz2", 600usize),
        ("librustc_driver.bz2", 600usize),
        ("text.bz2", 600usize),
    ];
    for (file, dmg) in corpora {
        let p = base.join(file);
        if p.exists() {
            run_corpus(file, &p, dmg);
        } else {
            eprintln!("SKIP missing {}", p.display());
        }
    }
}
