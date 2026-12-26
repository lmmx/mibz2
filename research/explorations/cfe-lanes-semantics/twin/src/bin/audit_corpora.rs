//! Real-corpus empirical audit across wikidata.bz2, cargo.bz2, librustc_driver.bz2, and text.bz2.
//!
//! Runs:
//! 1. Full `cfe-lanes` (`one`, `two`, `three`) differential verification vs shipped `mibz2::cfe::Stage`
//!    (exact bytes, `pos256`, `crc`, `orig_ptr`, `seq`, `max_len`, `eob`, `end_bit`, errors).
//! 2. Instrumented Lean-mirrored semantic twin across every block (collecting exact `k`-budget peaks,
//!    step-3 `k` distribution, `RUNEND` surplus counts, `ODD` counts, `split`/`guard`/`careful` counts,
//!    and `min(inp - 8)` safety headroom).
//! 3. Systematic tail-truncation sweep checking exact delegation vs shipped Stage, including counting
//!    any blocks accepted by shipped Stage via zero-padded trailing bits that `lanes` delegates.

use cfe_lanes::{differ, Block, Decoder};
use cfe_lanes_twin::*;
use mibz2::cfe::Stage;
use std::time::Instant;

fn audit_corpus(name: &str, path: &str, vb_sample_every: usize, trunc_blocks: usize) {
    let data = std::fs::read(path).unwrap_or_else(|e| panic!("read {path}: {e}"));
    let blocks = scan_blocks(&data);
    let mut stage = Stage::default();
    let mut dec = Decoder::<cfe_lanes::tree::Plain>::default();
    let mut outs: [Block; 3] = Default::default();

    let t0 = Instant::now();
    let mut total_stats = TwinStats::new();
    let mut asm_one_ok = 0u64;
    let mut asm_one_asked = 0u64;
    let mut asm_two_ok = 0u64;
    let mut asm_three_ok = 0u64;
    let mut total_syms = 0u64;
    let mut total_pos256 = 0u64;
    let mut asm_exits_looked = 0u64;
    let mut asm_exits_guard = 0u64;
    let mut asm_exits_split = 0u64;
    let mut asm_exits_careful = 0u64;

    for (i, &(level, bit, end_bit)) in blocks.iter().enumerate() {
        // 1. Actual assembly `one` vs shipped
        let want = stage.read(&data, bit, level);
        dec.one(&data, bit, level, &mut outs[0]);
        if let Some(e) = differ(&outs[0], &want) {
            panic!("{name} block {i} one mismatch: {e}");
        }
        asm_one_ok += 1;
        if outs[0].shipped.is_some() {
            asm_one_asked += 1;
        }
        asm_exits_looked += outs[0].exits.looked;
        asm_exits_guard += outs[0].exits.guard;
        asm_exits_split += outs[0].exits.split;
        asm_exits_careful += outs[0].exits.careful;
        total_syms += outs[0].bytes.len() as u64;
        total_pos256 += outs[0].pos256.len() as u64;

        // 2. Instrumented Lean-mirrored semantic twin
        let check_vb = i % vb_sample_every == 0;
        let (twin_end, st) = run_instrumented_twin(&data, bit, level, check_vb);
        assert_eq!(st.valid_buf_failures, 0, "{name} block {i} ValidBuf failure!");
        match (&twin_end, &want.0) {
            (TwinEnd::Whole { bit: tb, bytes, pos256 }, Some(Ok(ws))) => {
                assert_eq!(*tb, end_bit, "{name} block {i} twin end_bit mismatch");
                assert_eq!(bytes.as_slice(), ws.bytes(), "{name} block {i} twin bytes mismatch");
                assert_eq!(pos256.as_slice(), ws.pos256(), "{name} block {i} twin pos256 mismatch");
            }
            _ => panic!("{name} block {i} twin vs shipped kind mismatch"),
        }
        total_stats.merge(&st);
        if let Some(Ok(b)) = want.0 {
            stage.give(b);
        }

        // 3. Actual assembly `two` vs shipped (on consecutive same-level pairs)
        if i + 1 < blocks.len() && blocks[i + 1].0 == level && i % 2 == 0 {
            let b2 = blocks[i + 1].1;
            dec.two([&data, &data], [bit, b2], level, (&mut outs[..2]).try_into().unwrap());
            for (lane, &lb) in [bit, b2].iter().enumerate() {
                let w = stage.read(&data, lb, level);
                if let Some(e) = differ(&outs[lane], &w) {
                    panic!("{name} pair ({i}, {}) lane {lane}: {e}", i + 1);
                }
                if let Some(Ok(s)) = w.0 {
                    stage.give(s);
                }
            }
            asm_two_ok += 2;
        }

        // 4. Actual assembly `three` vs shipped (on consecutive same-level triples)
        if i + 2 < blocks.len() && blocks[i + 1].0 == level && blocks[i + 2].0 == level && i % 3 == 0 {
            let b2 = blocks[i + 1].1;
            let b3 = blocks[i + 2].1;
            dec.three([&data, &data, &data], [bit, b2, b3], level, &mut outs);
            for (lane, &lb) in [bit, b2, b3].iter().enumerate() {
                let w = stage.read(&data, lb, level);
                if let Some(e) = differ(&outs[lane], &w) {
                    panic!("{name} triple ({i}, {}, {}) lane {lane}: {e}", i + 1, i + 2);
                }
                if let Some(Ok(s)) = w.0 {
                    stage.give(s);
                }
            }
            asm_three_ok += 3;
        }
    }

    // 5. Tail-truncation & isolated-block sweep on `trunc_blocks` evenly spaced blocks
    let mut trunc_cases = 0u64;
    let mut trunc_sound_shipped = 0u64;
    let mut trunc_delegated_sound = 0u64;
    let mut trunc_refused_alike = 0u64;
    let mut isolated_splits = 0u64;
    let step = (blocks.len() / trunc_blocks.max(1)).max(1);
    for (i, &(level, bit, end_bit)) in blocks.iter().enumerate().step_by(step).take(trunc_blocks) {
        let own = data[(bit / 8) as usize..end_bit.div_ceil(8) as usize].to_vec();
        let b0 = bit % 8;
        // Full isolated block
        dec.one(&own, b0, level, &mut outs[0]);
        let w0 = stage.read(&own, b0, level);
        assert!(differ(&outs[0], &w0).is_none(), "{name} isolated block {i}");
        isolated_splits += outs[0].exits.split;
        if let Some(Ok(s)) = w0.0 {
            stage.give(s);
        }
        // Cut 0..=200 bytes from tail
        let max_cut = 200.min(own.len());
        for cut in 0..=max_cut {
            let sl = &own[..own.len() - cut];
            let w = stage.read(sl, b0, level);
            dec.one(sl, b0, level, &mut outs[0]);
            if let Some(e) = differ(&outs[0], &w) {
                panic!("{name} block {i} tail-{cut}: {e}");
            }
            trunc_cases += 1;
            match w.0 {
                Some(Ok(s)) => {
                    trunc_sound_shipped += 1;
                    if outs[0].shipped.is_some() {
                        trunc_delegated_sound += 1;
                    }
                    stage.give(s);
                }
                _ => trunc_refused_alike += 1,
            }
        }
    }

    let elapsed = t0.elapsed().as_secs_f64();
    let s = &total_stats;
    println!("=== CORPUS: {name} ({} blocks, {:.2} MB bz2, {total_syms} syms, {total_pos256} pos256, {:.2}s) ===",
        blocks.len(), data.len() as f64 / (1024.0 * 1024.0), elapsed);
    println!("  asm parity: one={asm_one_ok} (asked={asm_one_asked}), two={asm_two_ok}, three={asm_three_ok}, 0 mismatches");
    println!("  asm exits (whole file): looked={asm_exits_looked}, guard={asm_exits_guard}, split={asm_exits_split}, careful={asm_exits_careful}");
    println!("  twin batches={}/lookups={} ({:.3} syms/lookup), refills: step3={} odd={} sym256={}",
        s.fast_batches, s.lookups, total_syms as f64 / s.lookups.max(1) as f64,
        s.refills_step3, s.refills_odd, s.refills_256);
    println!("  twin ODD: short_long(11..16)={} long(17..20)={} sym256={} odd_to_runend={}",
        s.odd_short_long, s.odd_long, s.odd_256, s.odd_to_runend);
    println!("  twin RUNEND: total={} surplus=[{}, {}, {}]",
        s.run_ends, s.runend_surplus[0], s.runend_surplus[1], s.runend_surplus[2]);
    println!("  twin max k: batch_start={} step0={} step1={} step2={} step3_peek={} step3_after={} runend_in={} runend_out={} odd_in={} odd_pre_refill={} odd_no_refill_out={}",
        s.max_k_batch_start, s.max_k_step0_end, s.max_k_step1_end, s.max_k_step2_end,
        s.max_k_step3_peek, s.max_k_step3_after, s.max_k_runend_enter, s.max_k_runend_exit,
        s.max_k_odd_enter, s.max_k_odd_before_refill, s.max_k_odd_no_refill_exit);
    let top_hist: Vec<String> = (40..64)
        .filter(|&k| s.k_step3_hist[k] > 0)
        .map(|k| format!("k={k}:{}", s.k_step3_hist[k]))
        .collect();
    println!("  step3 k>=40 hist: {}", if top_hist.is_empty() { "none".to_string() } else { top_hist.join(" ") });
    println!("  min(inp-8)={} ValidBuf checks={} failures={}", s.min_inp_minus_8, s.valid_buf_checks, s.valid_buf_failures);
    println!("  isolated splits={isolated_splits} trunc_cases={trunc_cases} sound_shipped={trunc_sound_shipped} delegated_sound={trunc_delegated_sound} refused_alike={trunc_refused_alike}");
    println!("  twin splits={} guards={} carefuls={} looked={}", s.splits, s.guard_exits, s.careful_entries, s.looked_exits);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let corpora: &[(&str, &str, usize, usize)] = if args.is_empty() {
        &[
            ("wikidata", "/home/antigravity/shared-corpora/wikidata.bz2", 20, 12),
            ("text", "/home/antigravity/shared-corpora/text.bz2", 10, 8),
            ("cargo", "/home/antigravity/shared-corpora/cargo.bz2", 10, 8),
            ("librustc_driver", "/home/antigravity/shared-corpora/librustc_driver.bz2", 40, 8),
        ]
    } else {
        panic!("no args expected")
    };
    for &(name, path, vb_every, trunc_b) in corpora {
        audit_corpus(name, path, vb_every, trunc_b);
    }
}
