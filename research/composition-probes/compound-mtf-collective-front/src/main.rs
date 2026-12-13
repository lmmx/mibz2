mod kernels;
mod rescue;
mod stage_c;
mod tables;

use kernels::{
    front_scalar_into, run_c1_ctrl, run_f0_fold_ctrl, run_f2_fold_pair16, run_m2_col_pair16,
    run_u0_u8_ctrl, run_u2_u8_pair16, run_u3_u8_triple8, run_v1_onepass_step16, run_v2_pair16,
    run_v2b_twopass_pair16, run_v3_triple8_pair16, run_v4_twochain_1t, run_v5_twochain_2t,
    FrontOut, MaximalFoldSink, SymU8,
};
use rescue::{run_r1_u8_2p_steps32, run_r2_2ch_steps32_1t, TwoChainPool};
use mibz2::block::Symbols;
use mibz2::runs::{self, Runs};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::hint::black_box;
use std::path::Path;
use std::time::Instant;

#[cfg(target_os = "linux")]
fn thread_cpu_ns() -> u64 {
    #[repr(C)]
    struct Timespec {
        tv_sec: i64,
        tv_nsec: i64,
    }
    extern "C" {
        fn clock_gettime(clk_id: i32, tp: *mut Timespec) -> i32;
    }
    const CLOCK_THREAD_CPUTIME_ID: i32 = 3;
    let mut ts = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    unsafe {
        clock_gettime(CLOCK_THREAD_CPUTIME_ID, &mut ts);
    }
    (ts.tv_sec as u64) * 1_000_000_000 + (ts.tv_nsec as u64)
}

#[cfg(not(target_os = "linux"))]
fn thread_cpu_ns() -> u64 {
    0
}

fn load_blocks(path: &Path) -> Vec<Symbols> {
    let data = std::fs::read(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let mut sc = Scanner::new(SliceSource(&data));
    let mut blocks = Vec::new();
    loop {
        match sc.next(Vec::new()).expect("scan corpus") {
            Event::Block { symbols, .. } => blocks.push(symbols),
            Event::Done => break,
        }
    }
    blocks
}

fn scrub_l3(buf: &mut [u8]) {
    // Touch 64 MiB at 64-byte stride to evict L1/L2/L3 cleanly.
    let mut acc = 0u64;
    for chunk in buf.chunks_exact_mut(64) {
        chunk[0] = chunk[0].wrapping_add(1);
        acc = acc.wrapping_add(chunk[0] as u64);
    }
    black_box(acc);
}

fn median_and_ci95(ratios: &[f64]) -> (f64, f64, f64) {
    let mut v = ratios.to_vec();
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    let med = if n % 2 == 1 {
        v[n / 2]
    } else {
        0.5 * (v[n / 2 - 1] + v[n / 2])
    };
    // Exact binomial order-statistic 95% CI index for n=13 is [2, 10] (97.75%) or [3, 9] (90.8%);
    // use exact conservative >=95% order-statistic indices.
    let (lo_idx, hi_idx) = match n {
        0..=5 => (0, n.saturating_sub(1)),
        6..=8 => (0, n - 1),
        9..=11 => (1, n - 2),
        12..=14 => (2, n - 3),
        15..=17 => (3, n - 4),
        _ => (n / 4, n - 1 - n / 4),
    };
    (med, v[lo_idx], v[hi_idx])
}

fn cmd_census(dir: &Path) {
    let corpora = [
        "wikidata.bz2",
        "text.bz2",
        "runs.bz2",
        "random.bz2",
        "records.bz2",
        "onebyte.bz2",
        "pattern.bz2",
    ];
    println!(
        "corpus\tblocks\tsyms\tlits\trun_syms%\tnn<8%\tnn<16%\tnn<32%\tnn>=32%\tpair16_cov%\ttriple8_cov%\ttakes_runs_blks"
    );
    for name in corpora {
        let p = dir.join(name);
        if !p.exists() {
            continue;
        }
        let blocks = load_blocks(&p);
        let mut tot_syms = 0u64;
        let mut tot_lits = 0u64;
        let mut tot_runs = 0u64;
        let mut lt8 = 0u64;
        let mut lt16 = 0u64;
        let mut lt32 = 0u64;
        let mut ge32 = 0u64;
        let mut pair16_lits = 0u64;
        let mut triple8_lits = 0u64;
        let mut tr_blks = 0u64;

        for b in &blocks {
            if runs::takes_runs(b) {
                tr_blks += 1;
            }
            // Collect literals per 64-symbol chunk to measure exact in-chunk PAIR16 / TRIPLE8 hit rate!
            let end = b.syms.iter().position(|&s| s == b.eob).unwrap_or(b.syms.len());
            tot_syms += end as u64;
            for chunk in b.syms[..end].chunks(64) {
                let mut lits = [0u16; 64];
                let mut nl = 0usize;
                for &s in chunk {
                    if s <= 1 {
                        tot_runs += 1;
                    } else {
                        tot_lits += 1;
                        let nn = (s - 1).min(255);
                        if nn < 8 {
                            lt8 += 1;
                        }
                        if nn < 16 {
                            lt16 += 1;
                        }
                        if nn < 32 {
                            lt32 += 1;
                        } else {
                            ge32 += 1;
                        }
                        lits[nl] = s;
                        nl += 1;
                    }
                }
                // Greedy PAIR16 simulation matching V2_pair16
                let mut i = 0;
                while i < nl {
                    if i + 1 < nl && (lits[i] | lits[i + 1]) < 17 {
                        pair16_lits += 2;
                        i += 2;
                    } else {
                        i += 1;
                    }
                }
                // Greedy TRIPLE8 simulation matching V3_triple8_pair16
                let mut j = 0;
                while j < nl {
                    if j + 2 < nl && (lits[j] | lits[j + 1] | lits[j + 2]) < 9 {
                        triple8_lits += 3;
                        j += 3;
                    } else {
                        j += 1;
                    }
                }
            }
        }
        let l = tot_lits.max(1) as f64;
        let s = tot_syms.max(1) as f64;
        println!(
            "{}\t{}\t{}\t{}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{}/{}",
            name,
            blocks.len(),
            tot_syms,
            tot_lits,
            100.0 * tot_runs as f64 / s,
            100.0 * lt8 as f64 / l,
            100.0 * lt16 as f64 / l,
            100.0 * lt32 as f64 / l,
            100.0 * ge32 as f64 / l,
            100.0 * pair16_lits as f64 / l,
            100.0 * triple8_lits as f64 / l,
            tr_blks,
            blocks.len()
        );
    }
}

fn cmd_verify(dir: &Path) {
    let k = Kernels::detect();
    let corpora = [
        "wikidata.bz2",
        "text.bz2",
        "runs.bz2",
        "random.bz2",
        "records.bz2",
        "onebyte.bz2",
        "pattern.bz2",
    ];
    let mut total_blocks = 0usize;
    let mut total_runs = 0u64;
    let mut total_rows = 0u64;

    for name in corpora {
        let p = dir.join(name);
        if !p.exists() {
            continue;
        }
        let blocks = load_blocks(&p);
        let mut r_shipped = Runs::default();
        let mut f_ref = FrontOut::default();
        let mut f_arm = FrontOut::default();
        let mut sink_ref = MaximalFoldSink::default();
        let mut sink_f0 = MaximalFoldSink::default();
        let mut sink_f2 = MaximalFoldSink::default();
        let mut ll_ref = Vec::new();
        let mut ll_arm = Vec::new();
        let mut cnt_ref = [0u32; 256];
        let mut cnt_arm = [0u32; 256];

        for (bi, b) in blocks.iter().enumerate() {
            let n_ship = runs::front(b, &mut r_shipped, k).expect("shipped front");
            let n_ref = front_scalar_into(b, &mut f_ref).expect("scalar front");
            assert_eq!(n_ship, n_ref, "{name} blk {bi}: shipped vs scalar len");
            assert_eq!(
                r_shipped.records(),
                f_ref.runs.as_slice(),
                "{name} blk {bi}: shipped vs scalar runs"
            );

            let u = SymU8::from_symbols(b);

            type ArmFn = (&'static str, Box<dyn Fn(&Symbols, &SymU8, &mut FrontOut) -> usize>);
            let arms: Vec<ArmFn> = vec![
                ("C1_ctrl", Box::new(|b, _, f| run_c1_ctrl(b, f).unwrap())),
                ("V1_step16", Box::new(|b, _, f| run_v1_onepass_step16(b, f).unwrap())),
                ("V2_pair16", Box::new(|b, _, f| run_v2_pair16(b, f).unwrap())),
                ("V2b_2p_pair16", Box::new(|b, _, f| run_v2b_twopass_pair16(b, f).unwrap())),
                ("V3_triple8", Box::new(|b, _, f| run_v3_triple8_pair16(b, f).unwrap())),
                ("V4_2ch_1t", Box::new(|b, _, f| run_v4_twochain_1t(b, f).unwrap())),
                ("V5_2ch_2t", Box::new(|b, _, f| run_v5_twochain_2t(b, f).unwrap())),
                ("U0_u8_ctrl", Box::new(|b, u, f| run_u0_u8_ctrl(u, b, f).unwrap())),
                ("U2_u8_pair16", Box::new(|b, u, f| run_u2_u8_pair16(u, b, f).unwrap())),
                ("U3_u8_triple8", Box::new(|b, u, f| run_u3_u8_triple8(u, b, f).unwrap())),
            ];
            for (aname, afn) in &arms {
                let n = afn(b, &u, &mut f_arm);
                assert_eq!(n, n_ref, "{name} blk {bi} {aname}: n mismatch");
                assert_eq!(f_arm.counts, f_ref.counts, "{name} blk {bi} {aname}: counts mismatch");
                assert_eq!(
                    f_arm.runs.len(),
                    f_ref.runs.len(),
                    "{name} blk {bi} {aname}: runs len mismatch"
                );
                assert_eq!(f_arm.runs, f_ref.runs, "{name} blk {bi} {aname}: runs content mismatch");
            }

            // Stage B FoldSink parity
            sink_ref.from_front_out(&f_ref);
            let nf0 = run_f0_fold_ctrl(b, &mut sink_f0).unwrap();
            let nf2 = run_f2_fold_pair16(b, &mut sink_f2).unwrap();
            assert_eq!(nf0, n_ref, "{name} blk {bi} F0 len");
            assert_eq!(nf2, n_ref, "{name} blk {bi} F2 len");
            assert_eq!(sink_f0.counts, sink_ref.counts, "{name} blk {bi} F0 counts");
            assert_eq!(sink_f2.counts, sink_ref.counts, "{name} blk {bi} F2 counts");
            assert_eq!(sink_f0.packed, sink_ref.packed, "{name} blk {bi} F0 packed");
            assert_eq!(sink_f2.packed, sink_ref.packed, "{name} blk {bi} F2 packed");

            // Stage B Column-route mtf::mtf parity
            let nm0 = mtf::mtf(b, &mut ll_ref, &mut cnt_ref, k).unwrap();
            let nm2 = run_m2_col_pair16(b, &mut ll_arm, &mut cnt_arm).unwrap();
            assert_eq!(nm2, nm0, "{name} blk {bi} M2 len");
            assert_eq!(cnt_arm, cnt_ref, "{name} blk {bi} M2 counts");
            assert_eq!(ll_arm, ll_ref, "{name} blk {bi} M2 ll");

            total_blocks += 1;
            total_runs += f_ref.runs.len() as u64;
            total_rows += n_ref as u64;
        }
        println!("VERIFY PASS: {name} ({} blocks)", blocks.len());
    }
    println!(
        "ALL CORPORA VERIFY PASS: {} blocks, {} run records, {} BWT rows — 0 mismatches across 13 arms.",
        total_blocks, total_runs, total_rows
    );
}

fn cmd_bench(dir: &Path, repeats: usize, cold: bool) {
    let k = Kernels::detect();
    let corpora = ["wikidata.bz2", "text.bz2", "runs.bz2", "random.bz2", "records.bz2"];
    let mut scrub = if cold { vec![0u8; 64 * 1024 * 1024] } else { Vec::new() };
    let mode_tag = if cold { "cold64" } else { "warm" };

    println!("=== STAGE A: runs::front (Vec<u16>, mode={mode_tag}, n={repeats}) ===");
    println!(
        "corpus\tarm\tmed_ms\tratio_vs_C1\tci95_lo\tci95_hi\twins_vs_C1\tratio_vs_C0\twins_vs_C0"
    );

    for name in corpora {
        let p = dir.join(name);
        if !p.exists() {
            continue;
        }
        let blocks = load_blocks(&p);
        let u8_blocks: Vec<SymU8> = blocks.iter().map(SymU8::from_symbols).collect();

        // Warmup once
        let mut r_ship = Runs::default();
        let mut f_out = FrontOut::default();
        for b in &blocks {
            let _ = runs::front(b, &mut r_ship, k);
            let _ = run_v2_pair16(b, &mut f_out);
        }

        let arm_names = [
            "C0_shipped",
            "C1_samebin",
            "V1_step16",
            "V2b_2p_pair16",
            "V2_pair16",
            "V3_triple8",
            "V4_2ch_1t",
            "V5_2ch_2t_wall",
            "U0_u8_ctrl",
            "U2_u8_pair16",
            "U3_u8_triple8",
        ];
        let n_arms = arm_names.len();
        let mut times_ns = vec![vec![0u64; repeats]; n_arms];

        for rep in 0..repeats {
            // Rotated alternating order to eliminate drift/order bias
            for step in 0..n_arms {
                let ai = (rep + step) % n_arms;
                if cold {
                    scrub_l3(&mut scrub);
                }
                let mut checksum = 0u64;
                let t_wall = Instant::now();
                let t0 = thread_cpu_ns();
                match ai {
                    0 => {
                        for b in &blocks {
                            checksum = checksum.wrapping_add(runs::front(b, &mut r_ship, k).unwrap() as u64);
                        }
                    }
                    1 => {
                        for b in &blocks {
                            checksum = checksum.wrapping_add(run_c1_ctrl(b, &mut f_out).unwrap() as u64);
                        }
                    }
                    2 => {
                        for b in &blocks {
                            checksum = checksum.wrapping_add(run_v1_onepass_step16(b, &mut f_out).unwrap() as u64);
                        }
                    }
                    3 => {
                        for b in &blocks {
                            checksum = checksum.wrapping_add(run_v2b_twopass_pair16(b, &mut f_out).unwrap() as u64);
                        }
                    }
                    4 => {
                        for b in &blocks {
                            checksum = checksum.wrapping_add(run_v2_pair16(b, &mut f_out).unwrap() as u64);
                        }
                    }
                    5 => {
                        for b in &blocks {
                            checksum = checksum.wrapping_add(run_v3_triple8_pair16(b, &mut f_out).unwrap() as u64);
                        }
                    }
                    6 => {
                        for b in &blocks {
                            checksum = checksum.wrapping_add(run_v4_twochain_1t(b, &mut f_out).unwrap() as u64);
                        }
                    }
                    7 => {
                        for b in &blocks {
                            checksum = checksum.wrapping_add(run_v5_twochain_2t(b, &mut f_out).unwrap() as u64);
                        }
                    }
                    8 => {
                        for (b, u) in blocks.iter().zip(&u8_blocks) {
                            checksum = checksum.wrapping_add(run_u0_u8_ctrl(u, b, &mut f_out).unwrap() as u64);
                        }
                    }
                    9 => {
                        for (b, u) in blocks.iter().zip(&u8_blocks) {
                            checksum = checksum.wrapping_add(run_u2_u8_pair16(u, b, &mut f_out).unwrap() as u64);
                        }
                    }
                    10 => {
                        for (b, u) in blocks.iter().zip(&u8_blocks) {
                            checksum = checksum.wrapping_add(run_u3_u8_triple8(u, b, &mut f_out).unwrap() as u64);
                        }
                    }
                    _ => unreachable!(),
                }
                let dt_cpu = thread_cpu_ns().saturating_sub(t0);
                let dt_wall = t_wall.elapsed().as_nanos() as u64;
                black_box(checksum);
                // Use wall for 2-thread V5, thread CPU for all 1-thread arms
                times_ns[ai][rep] = if ai == 7 { dt_wall } else { dt_cpu };
            }
        }

        for ai in 0..n_arms {
            let mut sorted = times_ns[ai].clone();
            sorted.sort_unstable();
            let med_ms = sorted[repeats / 2] as f64 / 1e6;
            let r_c1: Vec<f64> = (0..repeats)
                .map(|r| times_ns[ai][r] as f64 / times_ns[1][r] as f64)
                .collect();
            let r_c0: Vec<f64> = (0..repeats)
                .map(|r| times_ns[ai][r] as f64 / times_ns[0][r] as f64)
                .collect();
            let (m1, lo1, hi1) = median_and_ci95(&r_c1);
            let (m0, _, _) = median_and_ci95(&r_c0);
            let w1 = r_c1.iter().filter(|&&x| x < 1.0).count();
            let w0 = r_c0.iter().filter(|&&x| x < 1.0).count();
            println!(
                "{}\t{}\t{:.3}\t{:.4}\t{:.4}\t{:.4}\t{}/{}\t{:.4}\t{}/{}",
                name, arm_names[ai], med_ms, m1, lo1, hi1, w1, repeats, m0, w0, repeats
            );
        }
    }

    println!("\n=== STAGE B: FoldSink (F0 vs F2) & Column mtf::mtf (M0 vs M2) (mode={mode_tag}, n={repeats}) ===");
    println!("corpus\tpair\tctrl_ms\tcand_ms\tratio\tci95_lo\tci95_hi\twins");
    for name in corpora {
        let p = dir.join(name);
        if !p.exists() {
            continue;
        }
        let blocks = load_blocks(&p);
        let mut sink = MaximalFoldSink::default();
        let mut ll = Vec::new();
        let mut cnt = [0u32; 256];

        // F0 vs F2
        let mut f0_ns = vec![0u64; repeats];
        let mut f2_ns = vec![0u64; repeats];
        for rep in 0..repeats {
            for step in 0..2 {
                let is_cand = (rep + step) % 2 == 1;
                if cold {
                    scrub_l3(&mut scrub);
                }
                let t0 = thread_cpu_ns();
                let mut acc = 0u64;
                for b in &blocks {
                    let n = if is_cand {
                        run_f2_fold_pair16(b, &mut sink).unwrap()
                    } else {
                        run_f0_fold_ctrl(b, &mut sink).unwrap()
                    };
                    acc = acc.wrapping_add(n as u64);
                }
                let dt = thread_cpu_ns().saturating_sub(t0);
                black_box(acc);
                if is_cand {
                    f2_ns[rep] = dt;
                } else {
                    f0_ns[rep] = dt;
                }
            }
        }
        let rf: Vec<f64> = (0..repeats)
            .map(|r| f2_ns[r] as f64 / f0_ns[r] as f64)
            .collect();
        let (mf, lof, hif) = median_and_ci95(&rf);
        let wf = rf.iter().filter(|&&x| x < 1.0).count();
        let mut s0 = f0_ns.clone();
        s0.sort_unstable();
        let mut s2 = f2_ns.clone();
        s2.sort_unstable();
        println!(
            "{}\tF2/F0_fold\t{:.3}\t{:.3}\t{:.4}\t{:.4}\t{:.4}\t{}/{}",
            name,
            s0[repeats / 2] as f64 / 1e6,
            s2[repeats / 2] as f64 / 1e6,
            mf,
            lof,
            hif,
            wf,
            repeats
        );

        // M0 vs M2 (Column mtf::mtf)
        let mut m0_ns = vec![0u64; repeats];
        let mut m2_ns = vec![0u64; repeats];
        for rep in 0..repeats {
            for step in 0..2 {
                let is_cand = (rep + step) % 2 == 1;
                if cold {
                    scrub_l3(&mut scrub);
                }
                let t0 = thread_cpu_ns();
                let mut acc = 0u64;
                for b in &blocks {
                    let n = if is_cand {
                        run_m2_col_pair16(b, &mut ll, &mut cnt).unwrap()
                    } else {
                        mtf::mtf(b, &mut ll, &mut cnt, k).unwrap()
                    };
                    acc = acc.wrapping_add(n as u64);
                }
                let dt = thread_cpu_ns().saturating_sub(t0);
                black_box(acc);
                if is_cand {
                    m2_ns[rep] = dt;
                } else {
                    m0_ns[rep] = dt;
                }
            }
        }
        let rm: Vec<f64> = (0..repeats)
            .map(|r| m2_ns[r] as f64 / m0_ns[r] as f64)
            .collect();
        let (mm, lom, him) = median_and_ci95(&rm);
        let wm = rm.iter().filter(|&&x| x < 1.0).count();
        let mut sm0 = m0_ns.clone();
        sm0.sort_unstable();
        let mut sm2 = m2_ns.clone();
        sm2.sort_unstable();
        println!(
            "{}\tM2/M0_col\t{:.3}\t{:.3}\t{:.4}\t{:.4}\t{:.4}\t{}/{}",
            name,
            sm0[repeats / 2] as f64 / 1e6,
            sm2[repeats / 2] as f64 / 1e6,
            mm,
            lom,
            him,
            wm,
            repeats
        );
    }
}

fn cmd_verify_rescue(dir: &Path) {
    let corpora = [
        "wikidata.bz2",
        "text.bz2",
        "runs.bz2",
        "random.bz2",
        "records.bz2",
        "onebyte.bz2",
        "pattern.bz2",
    ];
    let mut pool = TwoChainPool::new();
    let mut total_blocks = 0usize;
    let mut total_runs = 0u64;
    let mut total_rows = 0u64;

    for name in corpora {
        let p = dir.join(name);
        if !p.exists() {
            continue;
        }
        let blocks = load_blocks(&p);
        let mut f_ref = FrontOut::default();
        let mut f_arm = FrontOut::default();
        for (bi, b) in blocks.iter().enumerate() {
            let n_ref = front_scalar_into(b, &mut f_ref).expect("scalar front");
            let u = SymU8::from_symbols(b);

            let n1 = run_r1_u8_2p_steps32(&u, b, &mut f_arm).expect("R1");
            assert_eq!(n1, n_ref, "{name} blk {bi} R1 n");
            assert_eq!(f_arm.counts, f_ref.counts, "{name} blk {bi} R1 counts");
            assert_eq!(f_arm.runs, f_ref.runs, "{name} blk {bi} R1 runs");

            let n2 = run_r2_2ch_steps32_1t(b, &mut f_arm, None).expect("R2");
            assert_eq!(n2, n_ref, "{name} blk {bi} R2 n");
            assert_eq!(f_arm.counts, f_ref.counts, "{name} blk {bi} R2 counts");
            assert_eq!(f_arm.runs, f_ref.runs, "{name} blk {bi} R2 runs");

            let n3 = pool.run(b, &mut f_arm, 2048).expect("R3");
            assert_eq!(n3, n_ref, "{name} blk {bi} R3 n");
            assert_eq!(f_arm.counts, f_ref.counts, "{name} blk {bi} R3 counts");
            assert_eq!(f_arm.runs, f_ref.runs, "{name} blk {bi} R3 runs");

            total_blocks += 1;
            total_runs += f_ref.runs.len() as u64;
            total_rows += n_ref as u64;
        }
        println!("RESCUE VERIFY PASS: {name} ({} blocks)", blocks.len());
    }
    println!(
        "ALL RESCUE VERIFY PASS: {} blocks, {} run records, {} BWT rows — 0 mismatches across R1/R2/R3.",
        total_blocks, total_runs, total_rows
    );
}

fn cmd_bench_rescue(dir: &Path, repeats: usize, cold: bool) {
    let k = Kernels::detect();
    let mut pool = TwoChainPool::new();
    let mut scrub = if cold { vec![0u8; 64 * 1024 * 1024] } else { Vec::new() };
    let mode_tag = if cold { "cold64" } else { "warm" };

    println!("=== ATTEMPT 2 RESCUE (mode={mode_tag}, n={repeats}) ===");
    println!(
        "corpus\tarm\tmed_ms\tratio_vs_C1\tci95_lo\tci95_hi\twins_vs_C1\tratio_vs_C0\twins_vs_C0\textra"
    );

    let mut datasets: Vec<(String, Vec<Symbols>)> = Vec::new();
    for name in ["wikidata.bz2", "text.bz2", "runs.bz2", "random.bz2", "records.bz2"] {
        let p = dir.join(name);
        if p.exists() {
            let blocks = load_blocks(&p);
            if name == "wikidata.bz2" {
                let clone_sym = |b: &Symbols| Symbols {
                    crc: b.crc,
                    orig_ptr: b.orig_ptr,
                    seq_to_unseq: b.seq_to_unseq,
                    syms: b.syms.clone(),
                    eob: b.eob,
                    max_len: b.max_len,
                };
                let large100: Vec<Symbols> = blocks
                    .iter()
                    .filter(|b| b.syms.len() >= 100_000)
                    .map(clone_sym)
                    .collect();
                let large200: Vec<Symbols> = blocks
                    .iter()
                    .filter(|b| b.syms.len() >= 200_000)
                    .map(clone_sym)
                    .collect();
                datasets.push((name.to_string(), blocks));
                if !large100.is_empty() {
                    datasets.push((format!("wikidata_ge100k({}blk)", large100.len()), large100));
                }
                if !large200.is_empty() {
                    datasets.push((format!("wikidata_ge200k({}blk)", large200.len()), large200));
                }
            } else {
                datasets.push((name.to_string(), blocks));
            }
        }
    }

    for (name, blocks) in &datasets {
        let u8_blocks: Vec<SymU8> = blocks.iter().map(SymU8::from_symbols).collect();
        let mut r_ship = Runs::default();
        let mut f_out = FrontOut::default();

        // Warmup
        for (b, u) in blocks.iter().zip(&u8_blocks) {
            let _ = runs::front(b, &mut r_ship, k);
            let _ = run_r1_u8_2p_steps32(u, b, &mut f_out);
            let _ = pool.run(b, &mut f_out, 2048);
        }

        let arm_names = [
            "C0_shipped",
            "C1_samebin",
            "R1_u8_2p_steps32",
            "R2_2ch_steps32_1t",
            "R3_2ch_steps32_2t_wall",
            "R3_2ch_steps32_2t_cpu",
        ];
        // Note: R3 wall and R3 proc-CPU come from the same execution (slot 4)
        let n_exec = 5usize;
        let mut times_ns = vec![vec![0u64; repeats]; arm_names.len()];
        let mut r2_rename_ns = vec![0u64; repeats];

        for rep in 0..repeats {
            for step in 0..n_exec {
                let ai = (rep + step) % n_exec;
                if cold {
                    scrub_l3(&mut scrub);
                }
                let mut checksum = 0u64;
                let (pu0, ps0) = stage_c::proc_cpu_us();
                let t_wall = Instant::now();
                let t0 = thread_cpu_ns();
                match ai {
                    0 => {
                        for b in blocks {
                            checksum = checksum.wrapping_add(runs::front(b, &mut r_ship, k).unwrap() as u64);
                        }
                    }
                    1 => {
                        for b in blocks {
                            checksum = checksum.wrapping_add(run_c1_ctrl(b, &mut f_out).unwrap() as u64);
                        }
                    }
                    2 => {
                        for (b, u) in blocks.iter().zip(&u8_blocks) {
                            checksum = checksum.wrapping_add(run_r1_u8_2p_steps32(u, b, &mut f_out).unwrap() as u64);
                        }
                    }
                    3 => {
                        let mut ren = 0u64;
                        for b in blocks {
                            checksum = checksum.wrapping_add(run_r2_2ch_steps32_1t(b, &mut f_out, Some(&mut ren)).unwrap() as u64);
                        }
                        r2_rename_ns[rep] = ren;
                    }
                    4 => {
                        for b in blocks {
                            checksum = checksum.wrapping_add(pool.run(b, &mut f_out, 2048).unwrap() as u64);
                        }
                    }
                    _ => unreachable!(),
                }
                let dt_cpu = thread_cpu_ns().saturating_sub(t0);
                let dt_wall = t_wall.elapsed().as_nanos() as u64;
                let (pu1, ps1) = stage_c::proc_cpu_us();
                let dt_proc_ns = ((pu1.saturating_sub(pu0)) + (ps1.saturating_sub(ps0))) * 1000;
                black_box(checksum);
                if ai == 4 {
                    times_ns[4][rep] = dt_wall;
                    times_ns[5][rep] = dt_proc_ns.max(1);
                } else {
                    times_ns[ai][rep] = dt_cpu;
                }
            }
        }

        let mut ren_sorted = r2_rename_ns.clone();
        ren_sorted.sort_unstable();
        let med_ren_ms = ren_sorted[repeats / 2] as f64 / 1e6;

        for ai in 0..arm_names.len() {
            let mut sorted = times_ns[ai].clone();
            sorted.sort_unstable();
            let med_ms = sorted[repeats / 2] as f64 / 1e6;
            let r_c1: Vec<f64> = (0..repeats)
                .map(|r| times_ns[ai][r] as f64 / times_ns[1][r] as f64)
                .collect();
            let r_c0: Vec<f64> = (0..repeats)
                .map(|r| times_ns[ai][r] as f64 / times_ns[0][r] as f64)
                .collect();
            let (m1, lo1, hi1) = median_and_ci95(&r_c1);
            let (m0, _, _) = median_and_ci95(&r_c0);
            let w1 = r_c1.iter().filter(|&&x| x < 1.0).count();
            let w0 = r_c0.iter().filter(|&&x| x < 1.0).count();
            let extra = if ai == 3 {
                format!("rename_ms={med_ren_ms:.3}")
            } else {
                "-".to_string()
            };
            println!(
                "{}\t{}\t{:.3}\t{:.4}\t{:.4}\t{:.4}\t{}/{}\t{:.4}\t{}/{}\t{}",
                name, arm_names[ai], med_ms, m1, lo1, hi1, w1, repeats, m0, w0, repeats, extra
            );
        }
    }
}

fn cmd_single(arm: &str, corpus_path: &Path, max_blocks: usize) {
    let k = Kernels::detect();
    let mut blocks = load_blocks(corpus_path);
    if max_blocks > 0 && blocks.len() > max_blocks {
        blocks.truncate(max_blocks);
    }
    let u8_blocks: Vec<SymU8> = blocks.iter().map(SymU8::from_symbols).collect();
    let mut r_ship = Runs::default();
    let mut f_out = FrontOut::default();
    let mut acc = 0u64;
    match arm {
        "C0_shipped" => {
            for b in &blocks {
                acc = acc.wrapping_add(runs::front(b, &mut r_ship, k).unwrap() as u64);
            }
        }
        "C1_samebin" => {
            for b in &blocks {
                acc = acc.wrapping_add(run_c1_ctrl(b, &mut f_out).unwrap() as u64);
            }
        }
        "V1_step16" => {
            for b in &blocks {
                acc = acc.wrapping_add(run_v1_onepass_step16(b, &mut f_out).unwrap() as u64);
            }
        }
        "V2b_2p_pair16" => {
            for b in &blocks {
                acc = acc.wrapping_add(run_v2b_twopass_pair16(b, &mut f_out).unwrap() as u64);
            }
        }
        "V2_pair16" => {
            for b in &blocks {
                acc = acc.wrapping_add(run_v2_pair16(b, &mut f_out).unwrap() as u64);
            }
        }
        "V3_triple8" => {
            for b in &blocks {
                acc = acc.wrapping_add(run_v3_triple8_pair16(b, &mut f_out).unwrap() as u64);
            }
        }
        "U0_u8_ctrl" => {
            for (b, u) in blocks.iter().zip(&u8_blocks) {
                acc = acc.wrapping_add(run_u0_u8_ctrl(u, b, &mut f_out).unwrap() as u64);
            }
        }
        "R1_u8_2p_steps32" => {
            for (b, u) in blocks.iter().zip(&u8_blocks) {
                acc = acc.wrapping_add(run_r1_u8_2p_steps32(u, b, &mut f_out).unwrap() as u64);
            }
        }
        "R2_2ch_steps32_1t" => {
            for b in &blocks {
                acc = acc.wrapping_add(run_r2_2ch_steps32_1t(b, &mut f_out, None).unwrap() as u64);
            }
        }
        other => {
            eprintln!("Unknown arm: {other}");
            std::process::exit(1);
        }
    }
    black_box(acc);
    println!("SINGLE {arm} blocks={} rows={acc}", blocks.len());
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!(
            "Usage: {} <census|verify|verify_rescue|bench|bench_cold|bench_rescue|bench_rescue_cold|stage_c|single> <arg> [repeats]",
            args[0]
        );
        std::process::exit(1);
    }
    match args[1].as_str() {
        "census" => cmd_census(Path::new(&args[2])),
        "verify" => {
            cmd_verify(Path::new(&args[2]));
            cmd_verify_rescue(Path::new(&args[2]));
        }
        "verify_rescue" => cmd_verify_rescue(Path::new(&args[2])),
        "bench" => {
            let repeats = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(13);
            cmd_bench(Path::new(&args[2]), repeats, false);
        }
        "bench_cold" => {
            let repeats = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(13);
            cmd_bench(Path::new(&args[2]), repeats, true);
        }
        "bench_rescue" => {
            let repeats = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(13);
            cmd_bench_rescue(Path::new(&args[2]), repeats, false);
        }
        "bench_rescue_cold" => {
            let repeats = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(13);
            cmd_bench_rescue(Path::new(&args[2]), repeats, true);
        }
        "stage_c" => {
            let repeats = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(9);
            stage_c::cmd_stage_c(Path::new(&args[2]), repeats);
        }
        "single" => {
            if args.len() < 4 {
                eprintln!("Usage: {} single <arm> <corpus_path> [max_blocks]", args[0]);
                std::process::exit(1);
            }
            let max_b = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(0);
            cmd_single(&args[2], Path::new(&args[3]), max_b);
        }
        other => {
            eprintln!("Unknown subcommand: {other}");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mibz2::ErrorKind;

    fn make_block(syms: Vec<u16>, eob: u16, max_len: usize, injective: bool) -> Symbols {
        let mut s2u = [0u8; 256];
        for i in 0..256 {
            s2u[i] = if injective {
                ((i * 37 + 13) & 255) as u8
            } else {
                (i & 7) as u8
            };
        }
        Symbols {
            crc: 0,
            orig_ptr: 0,
            seq_to_unseq: s2u,
            syms,
            eob,
            max_len,
        }
    }

    fn assert_all_arms_match(b: &Symbols) {
        let mut f_ref = FrontOut::default();
        let ref_res = front_scalar_into(b, &mut f_ref);
        let u = SymU8::from_symbols(b);

        let mut f = FrontOut::default();
        assert_eq!(run_c1_ctrl(b, &mut f), ref_res, "C1");
        if ref_res.is_ok() {
            assert_eq!(f.runs, f_ref.runs, "C1 runs");
            assert_eq!(f.counts, f_ref.counts, "C1 counts");
        }
        assert_eq!(run_v1_onepass_step16(b, &mut f), ref_res, "V1");
        if ref_res.is_ok() {
            assert_eq!(f.runs, f_ref.runs, "V1 runs");
            assert_eq!(f.counts, f_ref.counts, "V1 counts");
        }
        assert_eq!(run_v2_pair16(b, &mut f), ref_res, "V2");
        if ref_res.is_ok() {
            assert_eq!(f.runs, f_ref.runs, "V2 runs");
            assert_eq!(f.counts, f_ref.counts, "V2 counts");
        }
        assert_eq!(run_v2b_twopass_pair16(b, &mut f), ref_res, "V2b");
        if ref_res.is_ok() {
            assert_eq!(f.runs, f_ref.runs, "V2b runs");
            assert_eq!(f.counts, f_ref.counts, "V2b counts");
        }
        assert_eq!(run_v3_triple8_pair16(b, &mut f), ref_res, "V3");
        if ref_res.is_ok() {
            assert_eq!(f.runs, f_ref.runs, "V3 runs");
            assert_eq!(f.counts, f_ref.counts, "V3 counts");
        }
        assert_eq!(run_v4_twochain_1t(b, &mut f), ref_res, "V4");
        if ref_res.is_ok() {
            assert_eq!(f.runs, f_ref.runs, "V4 runs");
            assert_eq!(f.counts, f_ref.counts, "V4 counts");
        }
        assert_eq!(run_v5_twochain_2t(b, &mut f), ref_res, "V5");
        if ref_res.is_ok() {
            assert_eq!(f.runs, f_ref.runs, "V5 runs");
            assert_eq!(f.counts, f_ref.counts, "V5 counts");
        }
        assert_eq!(run_r2_2ch_steps32_1t(b, &mut f, None), ref_res, "R2");
        if ref_res.is_ok() {
            assert_eq!(f.runs, f_ref.runs, "R2 runs");
            assert_eq!(f.counts, f_ref.counts, "R2 counts");
        }
        let mut pool = TwoChainPool::new();
        assert_eq!(pool.run(b, &mut f, 2048), ref_res, "R3");
        if ref_res.is_ok() {
            assert_eq!(f.runs, f_ref.runs, "R3 runs");
            assert_eq!(f.counts, f_ref.counts, "R3 counts");
        }
        if ref_res.is_ok() && b.syms.contains(&b.eob) {
            assert_eq!(run_u0_u8_ctrl(&u, b, &mut f), ref_res, "U0");
            assert_eq!(f.runs, f_ref.runs, "U0 runs");
            assert_eq!(run_u2_u8_pair16(&u, b, &mut f), ref_res, "U2");
            assert_eq!(f.runs, f_ref.runs, "U2 runs");
            assert_eq!(run_u3_u8_triple8(&u, b, &mut f), ref_res, "U3");
            assert_eq!(f.runs, f_ref.runs, "U3 runs");
            assert_eq!(run_r1_u8_2p_steps32(&u, b, &mut f), ref_res, "R1");
            assert_eq!(f.runs, f_ref.runs, "R1 runs");
            assert_eq!(f.counts, f_ref.counts, "R1 counts");
        }

        // FoldSink parity
        let mut sink_ref = MaximalFoldSink::default();
        let mut sink_f0 = MaximalFoldSink::default();
        let mut sink_f2 = MaximalFoldSink::default();
        if let Ok(n) = ref_res {
            sink_ref.from_front_out(&f_ref);
            assert_eq!(run_f0_fold_ctrl(b, &mut sink_f0), Ok(n), "F0");
            assert_eq!(sink_f0.packed, sink_ref.packed, "F0 packed");
            assert_eq!(run_f2_fold_pair16(b, &mut sink_f2), Ok(n), "F2");
            assert_eq!(sink_f2.packed, sink_ref.packed, "F2 packed");
        } else {
            assert_eq!(run_f0_fold_ctrl(b, &mut sink_f0), ref_res, "F0 err");
            assert_eq!(run_f2_fold_pair16(b, &mut sink_f2), ref_res, "F2 err");
        }

        // Column mtf parity
        let mut ll_ref = Vec::new();
        let mut cnt_ref = [0u32; 256];
        let mut ll_m2 = Vec::new();
        let mut cnt_m2 = [0u32; 256];
        let mref = mtf::mtf_scalar(b, &mut ll_ref, &mut cnt_ref);
        let mm2 = run_m2_col_pair16(b, &mut ll_m2, &mut cnt_m2);
        assert_eq!(mm2, mref, "M2 res");
        if mref.is_ok() {
            assert_eq!(ll_m2, ll_ref, "M2 ll");
            assert_eq!(cnt_m2, cnt_ref, "M2 counts");
        }
    }

    #[test]
    fn chunk_boundary_and_eob_torture() {
        // EOB at every offset 0..130, opening runs 0..12, literals across 64-symbol seams
        for open_d in 0..8 {
            for eob_off in open_d..130 {
                let mut syms = vec![0u16; open_d];
                for i in open_d..eob_off {
                    let s = match i % 7 {
                        0 => 0,
                        1 => 1,
                        2 => 2,
                        3 => 5,
                        4 => 16,
                        5 => 24,
                        _ => 40,
                    };
                    syms.push(s);
                }
                syms.push(257);
                let b = make_block(syms, 257, 900_000, true);
                assert_all_arms_match(&b);
            }
        }
    }

    #[test]
    fn runs_straddling_64_boundary() {
        for pad in 50..66 {
            for run_d in 1..15 {
                let mut syms = vec![2u16; pad];
                for j in 0..run_d {
                    syms.push((j & 1) as u16);
                }
                syms.extend([3, 4, 5, 256, 2, 257]);
                let b = make_block(syms, 257, 900_000, true);
                assert_all_arms_match(&b);
            }
        }
    }

    #[test]
    fn large_twochain_and_symbol_256_and_noninjective() {
        // Trigger V4/V5 two-chain path (>= 2048 syms) with mixed hot/mid/cold/256 and runs > 127
        let mut syms = Vec::new();
        for i in 0..5000 {
            match i % 31 {
                0..=8 => syms.push(2 + (i % 7) as u16),
                9..=15 => syms.push(2 + (i % 15) as u16),
                16..=19 => syms.push(17 + (i % 16) as u16),
                20 => syms.push(256),
                21..=28 => syms.push((i & 1) as u16),
                _ => syms.push(33 + (i % 180) as u16),
            }
        }
        // Long run > 127 (8 digits -> ~255 rows)
        syms.extend([0, 1, 1, 0, 1, 0, 1, 1]);
        syms.push(257);
        assert_all_arms_match(&make_block(syms.clone(), 257, 900_000, true));
        assert_all_arms_match(&make_block(syms, 257, 900_000, false));
    }

    #[test]
    fn malformed_error_parity() {
        // 1. RunTooLong (22 consecutive run digits) at start, middle, and chunk boundary
        let mut s1 = vec![0u16; 22];
        s1.push(257);
        assert_eq!(front_scalar_into(&make_block(s1.clone(), 257, 900_000, true), &mut FrontOut::default()), Err(ErrorKind::RunTooLong));
        assert_all_arms_match(&make_block(s1, 257, 900_000, true));

        let mut s2 = vec![3u16; 55];
        s2.extend(vec![1u16; 22]);
        s2.push(257);
        assert_all_arms_match(&make_block(s2, 257, 900_000, true));

        // 2. BlockTooLong via literals and via run
        let s3 = vec![2, 3, 4, 5, 6, 257];
        assert_eq!(front_scalar_into(&make_block(s3.clone(), 257, 4, true), &mut FrontOut::default()), Err(ErrorKind::BlockTooLong));
        assert_all_arms_match(&make_block(s3, 257, 4, true));

        let s4 = vec![2, 1, 1, 1, 1, 257]; // 1 + 30 = 31 rows
        assert_all_arms_match(&make_block(s4, 257, 20, true));

        // 3. Missing EOB
        let s5 = vec![2, 3, 4, 0, 1, 5];
        assert_all_arms_match(&make_block(s5, 257, 900_000, true));

        // 4. Empty / zero-literal / opening-run-only block
        assert_all_arms_match(&make_block(vec![257], 257, 900_000, true));
        assert_all_arms_match(&make_block(vec![0, 1, 0, 257], 257, 900_000, true));
    }
}
