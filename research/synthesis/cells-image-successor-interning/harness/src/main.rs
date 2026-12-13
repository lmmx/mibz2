#![forbid(unsafe_code)]

use cells_image_successor_interning::{Arm, BlockStats, Workspace};
use mibz2::bwt::{build, walk, TVector};
use mibz2::mtf;
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::Kernels;
use std::env;
use std::fs::{self, File};
use std::hint::black_box;
use std::io::{BufWriter, Write};
use std::path::Path;

struct Block {
    idx: usize,
    n: usize,
    p: u32,
    recs: Vec<u16>,
    eager_admit: bool,
    lazy_admit: bool,
    walked: Vec<u8>,
}

fn load_blocks(path: &Path, min_rows: usize, keep_walked: bool) -> (usize, Vec<Block>) {
    let data = fs::read(path).expect("read wikidata.bz2");
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut tt = TVector::new();
    let mut syms = Vec::new();
    let mut blocks = Vec::new();
    let mut total_blocks = 0usize;
    let mut idx = 0usize;

    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        total_blocks += 1;
        mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
        let n = ll.len();
        if n >= min_rows {
            let mut recs = Vec::new();
            Workspace::encode_records(&ll, &mut recs);
            let mut walked = Vec::new();
            if keep_walked {
                build(&ll, &counts, &mut tt);
                walk(&tt, b.orig_ptr, &mut walked);
            }
            let eager_admit = recs.len() * 10 < n && recs.len() * 64 >= n;
            let lazy_admit = recs.len() * 20 < n * 3 && recs.len() * 64 >= n;
            blocks.push(Block {
                idx,
                n,
                p: b.orig_ptr,
                recs,
                eager_admit,
                lazy_admit,
                walked,
            });
            idx += 1;
        }
        syms = b.syms;
    }
    (total_blocks, blocks)
}

fn run_census(bz2_path: &Path, out_dir: &Path) {
    fs::create_dir_all(out_dir).expect("mkdir out_dir");
    // First check parity across ALL blocks (including < 65536 rows).
    let (total_all, all_blocks) = load_blocks(bz2_path, 1, true);
    assert_eq!(total_all, all_blocks.len());
    let mut ws = Workspace::new();
    let mut out = Vec::new();
    let mut small_checked = 0usize;
    for b in &all_blocks {
        if b.n < 65_536 {
            let budget = b.n * 4 + 32;
            for arm in Arm::ALL {
                out.fill(0xEE);
                ws.run_arm::<true>(arm, b.n, &b.recs, b.p, budget, &mut out);
                assert_eq!(out, b.walked, "small block {} mismatch on {}", b.idx, arm.name());
            }
            small_checked += 1;
        }
    }
    eprintln!(
        "Verified all {small_checked} small blocks (<65536 rows) across all {} arms (0 mismatches).",
        Arm::ALL.len()
    );

    // Filter to the standard 233 Wikidata blocks (n >= 65536).
    let blocks: Vec<&Block> = all_blocks.iter().filter(|b| b.n >= 65_536).collect();
    eprintln!("Standard Wikidata blocks (n >= 65536): {}", blocks.len());

    let csv_path = out_dir.join("blocks.csv");
    let mut csv = BufWriter::new(File::create(&csv_path).expect("create blocks.csv"));
    writeln!(
        csv,
        "block_idx,split,n,recs,eager_admit,lazy_admit,arm,full_period,cells,letters,short_births,long_births,marked_births,short_dedup,long_dedup,dedup_within_streak,dedup_cross_phase,dedup_via_mark_skip,long_dedup_ptr_hit,long_dedup_byte_fallback_hit,hash_probes_short,hash_probes_long,arena_bytes_written,rules_emitted,elim_d0,elim_d1,elim_d2,writer_arena_dispatches,writer_arena_bytes,writer_commands,writer_copy_bytes,writer_double_cmd_parents"
    )
    .unwrap();

    // Aggregates per (subset, arm)
    // Subsets: 0=all_233, 1=train_117(even), 2=heldout_116(odd), 3=eager_all, 4=lazy_all, 5=heldout_eager, 6=heldout_lazy
    let subset_names = [
        "all_233",
        "train_117",
        "heldout_116",
        "eager_all",
        "lazy_all",
        "heldout_eager",
        "heldout_lazy",
    ];
    const NARMS: usize = Arm::ALL.len();
    let mut agg = [[BlockStats::default(); NARMS]; 7];
    let mut subset_blocks = [0usize; 7];
    let mut subset_rows = [0u64; 7];
    let mut full_period_count = 0usize;

    for (bi, b) in blocks.iter().enumerate() {
        let is_heldout = bi % 2 == 1;
        let split = if is_heldout { "heldout" } else { "train" };
        let in_subset = [
            true,
            !is_heldout,
            is_heldout,
            b.eager_admit,
            b.lazy_admit,
            is_heldout && b.eager_admit,
            is_heldout && b.lazy_admit,
        ];
        for s in 0..7 {
            if in_subset[s] {
                subset_blocks[s] += 1;
                subset_rows[s] += b.n as u64;
            }
        }
        let budget = b.n * 2 + 64;
        let mut ctrl_st = BlockStats::default();
        for (ai, arm) in Arm::ALL.iter().copied().enumerate() {
            out.fill(0xEE);
            let st = ws.run_arm::<true>(arm, b.n, &b.recs, b.p, budget, &mut out);
            assert_eq!(out, b.walked, "block {bi} mismatch on {}", arm.name());
            if arm == Arm::Ctrl {
                ctrl_st = st;
                if st.full_period {
                    full_period_count += 1;
                }
            } else if ctrl_st.full_period
                && matches!(
                    arm,
                    Arm::IsFullPtr
                        | Arm::IsFullExact
                        | Arm::HashFull
                        | Arm::IsFullOpt
                        | Arm::IsStreakShared
                )
            {
                assert!(st.full_period, "block {bi}: {} lost full_period", arm.name());
                let delta_cmd = st.writer_commands as i64 - ctrl_st.writer_commands as i64;
                let expected = st.elim_d0 as i64 - st.elim_d2 as i64;
                assert_eq!(
                    delta_cmd, expected,
                    "block {bi} {}: Delta_cmd={delta_cmd} != D0-D2={expected}",
                    arm.name()
                );
            }
            for s in 0..7 {
                if in_subset[s] {
                    agg[s][ai].add_assign(&st);
                }
            }
            writeln!(
                csv,
                "{bi},{split},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                b.n,
                b.recs.len(),
                u8::from(b.eager_admit),
                u8::from(b.lazy_admit),
                arm.name(),
                u8::from(st.full_period),
                st.cells,
                st.letters,
                st.short_births,
                st.long_births,
                st.marked_births,
                st.short_dedup,
                st.long_dedup,
                st.dedup_within_streak,
                st.dedup_cross_phase,
                st.dedup_via_mark_skip,
                st.long_dedup_ptr_hit,
                st.long_dedup_byte_fallback_hit,
                st.hash_probes_short,
                st.hash_probes_long,
                st.arena_bytes_written,
                st.rules_emitted,
                st.elim_d0,
                st.elim_d1,
                st.elim_d2,
                st.writer_arena_dispatches,
                st.writer_arena_bytes,
                st.writer_commands,
                st.writer_copy_bytes,
                st.writer_double_cmd_parents
            )
            .unwrap();
        }
    }
    csv.flush().unwrap();

    eprintln!(
        "Verified all {} blocks ({full_period_count} full-period) across all {} arms (0 mismatches, Delta_cmd == D0 - D2 exact).",
        blocks.len(),
        Arm::ALL.len()
    );

    let sum_path = out_dir.join("summary.tsv");
    let mut sum = BufWriter::new(File::create(&sum_path).expect("create summary.tsv"));
    let hdr = "subset\tblocks\trows\tarm\tcells\tletters\tshort_births\tlong_births\tmarked_births\tshort_dedup\tlong_dedup\twithin_streak\tcross_phase\tmark_skip\tlong_ptr_hit\tlong_byte_fb\tprobes_short\tprobes_long\tarena_bytes\trules_emitted\tword_store_bytes\telim_d0\telim_d1\telim_d2\tw_arena_disp\tw_arena_bytes\tw_cmds\tw_copy_bytes\tw_dbl_parents";
    writeln!(sum, "{hdr}").unwrap();
    println!("{hdr}");
    for s in 0..7 {
        for (ai, arm) in Arm::ALL.iter().copied().enumerate() {
            let st = agg[s][ai];
            let word_store = st.arena_bytes_written + 16 * st.rules_emitted;
            let line = format!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                subset_names[s],
                subset_blocks[s],
                subset_rows[s],
                arm.name(),
                st.cells,
                st.letters,
                st.short_births,
                st.long_births,
                st.marked_births,
                st.short_dedup,
                st.long_dedup,
                st.dedup_within_streak,
                st.dedup_cross_phase,
                st.dedup_via_mark_skip,
                st.long_dedup_ptr_hit,
                st.long_dedup_byte_fallback_hit,
                st.hash_probes_short,
                st.hash_probes_long,
                st.arena_bytes_written,
                st.rules_emitted,
                word_store,
                st.elim_d0,
                st.elim_d1,
                st.elim_d2,
                st.writer_arena_dispatches,
                st.writer_arena_bytes,
                st.writer_commands,
                st.writer_copy_bytes,
                st.writer_double_cmd_parents,
            );
            writeln!(sum, "{line}").unwrap();
            if s == 0 || s == 2 || s == 5 || s == 6 {
                println!("{line}");
            }
        }
    }
    sum.flush().unwrap();
}

fn run_bench(bz2_path: &Path, rounds: usize, subset: &str) {
    let (_, all_233) = load_blocks(bz2_path, 65_536, false);
    let blocks: Vec<&Block> = all_233
        .iter()
        .enumerate()
        .filter(|&(i, b)| match subset {
            "all" => true,
            "heldout" => i % 2 == 1,
            "heldout_eager" => i % 2 == 1 && b.eager_admit,
            "heldout_lazy" => i % 2 == 1 && b.lazy_admit,
            "cg29" => i % 2 == 1 && (i / 2) % 4 == 0,
            _ => panic!("unknown subset {subset}"),
        })
        .map(|(_, b)| b)
        .collect();
    eprintln!(
        "Bench subset={subset}: {} blocks, {} rows, {rounds} paired interleaved rounds",
        blocks.len(),
        blocks.iter().map(|b| b.n as u64).sum::<u64>()
    );

    let mut ws = Workspace::new();
    let mut out = Vec::new();
    // Warmup once per arm (pre-allocates workspace buffers cleanly)
    for arm in Arm::ALL {
        for b in &blocks {
            let budget = b.n * 2 + 64;
            let _ = ws.run_arm_split(arm, b.n, &b.recs, b.p, budget, &mut out);
            black_box(&out);
        }
    }

    let narms = Arm::ALL.len();
    let mut c_ms = vec![Vec::with_capacity(rounds); narms];
    let mut w_ms = vec![Vec::with_capacity(rounds); narms];
    let mut t_ms = vec![Vec::with_capacity(rounds); narms];
    println!("round\tarm\tconstruct_ms\twriter_ms\ttotal_ms");
    for r in 0..rounds {
        for k in 0..narms {
            let ai = (r + k) % narms;
            let arm = Arm::ALL[ai];
            let mut c_ns = 0u128;
            let mut w_ns = 0u128;
            for b in &blocks {
                let budget = b.n * 2 + 64;
                let (dc, dw) = ws.run_arm_split(arm, b.n, &b.recs, b.p, budget, &mut out);
                c_ns += dc.as_nanos();
                w_ns += dw.as_nanos();
                black_box(out.first().copied());
            }
            let cm = c_ns as f64 / 1e6;
            let wm = w_ns as f64 / 1e6;
            let tm = cm + wm;
            c_ms[ai].push(cm);
            w_ms[ai].push(wm);
            t_ms[ai].push(tm);
            println!("{r}\t{}\t{cm:.3}\t{wm:.3}\t{tm:.3}", arm.name());
        }
    }

    fn median_iqr(v: &mut [f64]) -> (f64, f64) {
        v.sort_by(|a, b| a.total_cmp(b));
        let n = v.len();
        let med = if n % 2 == 1 {
            v[n / 2]
        } else {
            0.5 * (v[n / 2 - 1] + v[n / 2])
        };
        let q1 = v[n / 4];
        let q3 = v[(3 * n) / 4];
        (med, q3 - q1)
    }

    println!("\nSUMMARY (subset={subset}, rounds={rounds}, container-indicative):");
    println!("arm\tconstruct_med_ms\tconstruct_iqr\twriter_med_ms\twriter_iqr\ttotal_med_ms\ttotal_iqr\tratio_vs_ctrl");
    let (ctrl_tot, _) = median_iqr(&mut t_ms[0].clone());
    for ai in 0..narms {
        let (cm, ci) = median_iqr(&mut c_ms[ai]);
        let (wm, wi) = median_iqr(&mut w_ms[ai]);
        let (tm, ti) = median_iqr(&mut t_ms[ai]);
        println!(
            "{}\t{cm:.3}\t{ci:.3}\t{wm:.3}\t{wi:.3}\t{tm:.3}\t{ti:.3}\t{:.4}x",
            Arm::ALL[ai].name(),
            tm / ctrl_tot
        );
    }
}

#[inline(never)]
fn callgrind_target(ws: &mut Workspace, arm: Arm, blocks: &[&Block], out: &mut Vec<u8>) -> u64 {
    let mut acc = 0u64;
    for b in blocks {
        let budget = b.n * 2 + 64;
        ws.run_arm::<false>(arm, b.n, &b.recs, b.p, budget, out);
        acc = acc.wrapping_add(out[0] as u64).wrapping_add(out[out.len() - 1] as u64);
    }
    black_box(acc)
}

fn run_callgrind(bz2_path: &Path, arm_name: &str) {
    let arm = Arm::from_name(arm_name).expect("unknown arm");
    let (_, all_233) = load_blocks(bz2_path, 65_536, false);
    // Deterministic 29-block held-out slice: every 4th held-out block (odd indices 1, 9, 17, ..., 225)
    let blocks: Vec<&Block> = all_233
        .iter()
        .enumerate()
        .filter(|&(i, _)| i % 2 == 1 && (i / 2) % 4 == 0)
        .map(|(_, b)| b)
        .collect();
    assert_eq!(blocks.len(), 29);
    let mut ws = Workspace::new();
    let mut out = Vec::new();
    // Pre-size buffers once outside `callgrind_target` so allocation is excluded, matching steady-state worker pool.
    let max_n = blocks.iter().map(|b| b.n).max().unwrap();
    ws.run_arm::<false>(arm, blocks[0].n, &blocks[0].recs, blocks[0].p, max_n * 2 + 64, &mut out);
    let acc = callgrind_target(&mut ws, arm, &blocks, &mut out);
    eprintln!(
        "callgrind_done arm={} blocks={} rows={} acc={acc}",
        arm.name(),
        blocks.len(),
        blocks.iter().map(|b| b.n as u64).sum::<u64>()
    );
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 3 {
        eprintln!(
            "Usage:\n  {} census <wikidata.bz2> <out_dir>\n  {} bench <wikidata.bz2> <rounds> [subset]\n  {} callgrind <wikidata.bz2> <arm>",
            args[0], args[0], args[0]
        );
        std::process::exit(2);
    }
    match args[1].as_str() {
        "census" => {
            let out_dir = args.get(3).map(Path::new).unwrap_or(Path::new("data"));
            run_census(Path::new(&args[2]), out_dir);
        }
        "bench" => {
            let rounds: usize = args.get(3).map(|s| s.parse().unwrap()).unwrap_or(5);
            let subset = args.get(4).map(|s| s.as_str()).unwrap_or("heldout");
            run_bench(Path::new(&args[2]), rounds, subset);
        }
        "callgrind" => {
            let arm = args.get(3).expect("arm name");
            run_callgrind(Path::new(&args[2]), arm);
        }
        other => panic!("unknown mode: {other}"),
    }
}
