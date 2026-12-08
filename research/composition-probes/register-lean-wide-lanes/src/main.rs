#![forbid(unsafe_code)]

//! register-lean-wide-lanes: wider forward-lane Open walks with broadword-packed lane state.
//! See registration.md for the frozen question, arms and rule.

mod corpora;
mod open1;
mod open2;
mod wide;

use corpora::{build_guard_corpora, extract_blocks, load_or_build_wikidata_bz2, sha256_hex, BlockCase};
use open1::{walk_perm, LanesArena, Open1Kernel};
use open2::LabelledPerm;
use std::path::PathBuf;
use std::time::Instant;
use wide::{Form, Ws};

/// Open's shipped construction limit
const LIMIT: u32 = 16;

#[derive(Clone, Copy)]
enum Arm {
    /// the shipped walk replica (open1::walk_perm: K = 4, A = 16, boxed lane slabs)
    C0,
    W { k: usize, a: usize, form: Form },
}

fn arms() -> Vec<(String, Arm)> {
    let mut v = vec![("C0_shipped_k4a16".to_string(), Arm::C0)];
    for &(k, a) in &[(4, 16), (6, 24), (8, 32), (8, 16)] {
        for &(tag, form) in &[("S", Form::Split), ("P", Form::Packed)] {
            v.push((format!("{tag}{k}_a{a}"), Arm::W { k, a, form }));
        }
    }
    v
}

fn run_arm(arm: Arm, perm: &mut LabelledPerm, n: usize, arena: &mut LanesArena, ws: &mut Ws, out: &mut Vec<u8>) -> wide::WalkStats {
    match arm {
        Arm::C0 => {
            walk_perm(perm, n, arena, out);
            wide::WalkStats::default()
        }
        Arm::W { k, a, form } => wide::walk(perm, n, k, a, form, ws, out),
    }
}

fn build_perms(blocks: &[BlockCase]) -> Vec<LabelledPerm> {
    let mut k1 = Open1Kernel::default();
    blocks
        .iter()
        .map(|b| {
            let mut p = LabelledPerm::default();
            k1.construct(b.runs.records(), b.n as u32, b.orig_ptr, LIMIT, &mut p);
            p
        })
        .collect()
}

fn exact(name: &str, blocks: &[BlockCase]) -> usize {
    let mut k1 = Open1Kernel::default();
    let mut p = LabelledPerm::default();
    let mut arena = LanesArena::default();
    let mut ws = Ws::default();
    let mut out = Vec::new();
    let mut checks = 0;
    let mut fast = vec![0usize; arms().len()];
    for b in blocks {
        k1.construct(b.runs.records(), b.n as u32, b.orig_ptr, LIMIT, &mut p);
        let edges0 = p.edges.clone();
        for (ai, (an, arm)) in arms().into_iter().enumerate() {
            let st = run_arm(arm, &mut p, b.n, &mut arena, &mut ws, &mut out);
            assert_eq!(sha256_hex(&out), b.expected_ibwt_sha256, "{name} block {} arm {an}", b.index);
            assert!(p.edges == edges0, "{name} block {} arm {an}: tags not cleared", b.index);
            fast[ai] += st.fast as usize;
            checks += 1;
        }
    }
    let names: Vec<String> = arms().into_iter().map(|(n, _)| n).collect();
    println!("EXACT_OK\t{name}\tblocks={}\tchecks={checks}\tfast_by_arm={:?}", blocks.len(), names.iter().zip(&fast).map(|(n, f)| format!("{n}:{f}")).collect::<Vec<_>>());
    checks
}

/// Census of the held-out maps and of each arm's lane occupancy.
fn census(name: &str, blocks: &[BlockCase]) {
    let mut perms = build_perms(blocks);
    let (mut sm, mut sn, mut sw, mut se) = (0usize, 0usize, 0usize, 0usize);
    let mut maxbits = 0;
    for (b, p) in blocks.iter().zip(&perms) {
        sm += p.m as usize;
        sn += b.n;
        sw += p.lens.len();
        se += p.m as usize * 4 + p.lens.len() * 17 + p.spelling.len();
        maxbits = maxbits.max(p.bits);
    }
    println!(
        "CENSUS\t{name}\tblocks={}\tvisits={sm}\tbytes={sn}\tbytes_per_visit={:.3}\twords={sw}\tmap_bytes_mean={:.0}\tmax_link_bits={maxbits}",
        blocks.len(),
        sn as f64 / sm as f64,
        se as f64 / blocks.len() as f64
    );
    let mut arena = LanesArena::default();
    let mut ws = Ws::default();
    let mut out = Vec::new();
    for (an, arm) in arms() {
        if let Arm::W { .. } = arm {
            let (mut it, mut stp, mut fast) = (0u64, 0u64, 0usize);
            let mut rounds = [0u64; wide::KMAX + 1];
            for (b, p) in blocks.iter().zip(perms.iter_mut()) {
                let st = run_arm(arm, p, b.n, &mut arena, &mut ws, &mut out);
                it += st.iters;
                stp += st.steps;
                fast += st.fast as usize;
                for (r, x) in rounds.iter_mut().zip(st.rounds) {
                    *r += x;
                }
            }
            println!(
                "OCCUPANCY\t{name}\t{an}\tfast={fast}\tsteps={stp}\tlockstep_iters={it}\teff_lanes={:.3}\trun_calls_by_active={:?}",
                stp as f64 / it as f64,
                &rounds[1..]
            );
        }
    }
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let k = v.len();
    if k % 2 == 1 { v[k / 2] } else { 0.5 * (v[k / 2 - 1] + v[k / 2]) }
}

/// Timed rounds: each round walks every block once per arm, arms in a rotated order; one
/// worker thread per `threads`, each with its own copy of the maps, started behind a barrier.
/// Prints raw rows: round, arm, thread, ns, visits.
fn bench(name: &str, blocks: &[BlockCase], rounds: usize, threads: usize) {
    let base = build_perms(blocks);
    let visits: usize = base.iter().map(|p| p.m as usize).sum();
    let arms = arms();
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(threads));
    let mut handles = Vec::new();
    for t in 0..threads {
        let mut perms = base.clone();
        let ns: Vec<usize> = blocks.iter().map(|b| b.n).collect();
        let arms = arms.clone();
        let barrier = barrier.clone();
        let name = name.to_string();
        handles.push(std::thread::spawn(move || {
            let mut arena = LanesArena::default();
            let mut ws = Ws::default();
            let mut out = Vec::new();
            let mut rows = Vec::new();
            // warm-up: one pass of every arm
            for (_, arm) in &arms {
                for (p, &n) in perms.iter_mut().zip(&ns) {
                    run_arm(*arm, p, n, &mut arena, &mut ws, &mut out);
                }
            }
            for r in 0..rounds {
                for q in 0..arms.len() {
                    let ai = (q + r + t) % arms.len();
                    let (an, arm) = &arms[ai];
                    barrier.wait();
                    let t0 = Instant::now();
                    for (p, &n) in perms.iter_mut().zip(&ns) {
                        run_arm(*arm, p, n, &mut arena, &mut ws, &mut out);
                    }
                    let dt = t0.elapsed().as_nanos();
                    rows.push(format!("ROW\t{name}\tT{threads}\t{r}\t{an}\t{t}\t{dt}\t{visits}"));
                }
            }
            rows
        }));
    }
    let mut all = Vec::new();
    for h in handles {
        all.extend(h.join().unwrap());
    }
    for r in &all {
        println!("{r}");
    }
    // summary: per arm, median over (round, thread) of ns per visit, and paired ratio to C0
    let mut by: std::collections::BTreeMap<String, Vec<(usize, usize, f64)>> = Default::default();
    for r in &all {
        let f: Vec<&str> = r.split('\t').collect();
        let rd: usize = f[3].parse().unwrap();
        let th: usize = f[5].parse().unwrap();
        let ns: f64 = f[6].parse().unwrap();
        by.entry(f[4].to_string()).or_default().push((rd, th, ns / visits as f64));
    }
    let c0: std::collections::HashMap<(usize, usize), f64> =
        by["C0_shipped_k4a16"].iter().map(|&(r, t, x)| ((r, t), x)).collect();
    for (an, _) in &arms {
        let v = &by[an];
        let mut x: Vec<f64> = v.iter().map(|e| e.2).collect();
        let mut lr: Vec<f64> = v.iter().map(|&(r, t, x)| (x / c0[&(r, t)]).ln()).collect();
        let k = lr.len() as f64;
        let mean = lr.iter().sum::<f64>() / k;
        let sd = (lr.iter().map(|y| (y - mean).powi(2)).sum::<f64>() / (k - 1.0)).sqrt();
        let half = tcrit(lr.len() - 1) * sd / k.sqrt();
        let (mn, mx) = (x.iter().cloned().fold(f64::MAX, f64::min), x.iter().cloned().fold(0.0, f64::max));
        let med = median(&mut x);
        let _ = median(&mut lr);
        println!(
            "SUMMARY\t{name}\tT{threads}\t{an}\tns_per_visit_median={med:.3}\tspread={:.3}\tratio_vs_C0={:.4}\tci95=[{:.4},{:.4}]\tbytes_per_ns_per_thread={:.3}",
            mx / mn,
            mean.exp(),
            (mean - half).exp(),
            (mean + half).exp(),
            blocks.iter().map(|b| b.n).sum::<usize>() as f64 / visits as f64 / med
        );
    }
}

fn tcrit(df: usize) -> f64 {
    // two-sided 95% Student t
    const T: [f64; 31] = [
        0.0, 12.706, 4.303, 3.182, 2.776, 2.571, 2.447, 2.365, 2.306, 2.262, 2.228, 2.201, 2.179,
        2.160, 2.145, 2.131, 2.120, 2.110, 2.101, 2.093, 2.086, 2.080, 2.074, 2.069, 2.064, 2.060,
        2.056, 2.052, 2.048, 2.045, 2.042,
    ];
    if df < T.len() { T[df] } else { 1.96 }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = args.get(1).map(String::as_str).unwrap_or("census");
    let windows = PathBuf::from(args.get(2).expect("usage: MODE WINDOWS_DIR CACHE_BZ2 [rounds] [threads]"));
    let cache = PathBuf::from(args.get(3).expect("cache"));
    let rounds: usize = args.get(4).map(|s| s.parse().unwrap()).unwrap_or(11);
    let threads: usize = args.get(5).map(|s| s.parse().unwrap()).unwrap_or(1);
    let wiki = load_or_build_wikidata_bz2(&windows, &cache);
    let all = extract_blocks(&wiki);
    if mode == "exact" {
        let mut c = exact("wikidata_all_431", &all);
        for (g, bz) in build_guard_corpora(&PathBuf::from("../../..")) {
            c += exact(g, &extract_blocks(&bz));
        }
        println!("EXACT_TOTAL\tchecks={c}");
        return;
    }
    let open: Vec<BlockCase> = all.into_iter().filter(|b| b.open_admitted).collect();
    assert_eq!(open.len(), 233);
    let (train, held) = open.split_at(117);
    match mode {
        "census" => {
            census("wikidata_train117", train);
            census("wikidata_heldout116", held);
        }
        "dev" => bench("wikidata_train117", train, rounds, threads),
        "confirm" => bench("wikidata_heldout116", held, rounds, threads),
        _ => panic!("mode"),
    }
}
