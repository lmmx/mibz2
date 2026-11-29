//! A mutation fuzz loop against libbzip2: valid streams (several shapes, levels, crafted
//! blocks, several streams) mutated (bits flipped, bytes set, cut, spliced, inserted,
//! deleted), each decoded by libbzip2 and by the decoders under test (tests/common's
//! `candidates`: this crate's, sequential on both kernel sets, and now and then parallel;
//! any other in-process decoder behind `Candidate`). Errors must be errors: never different bytes, never bytes
//! where libbzip2 fails, never a panic. Where libbzip2 decodes what this decoder refuses
//! (a randomised block, an oversubscribed code past its alphabet), the case is counted by
//! its error.
//!
//! The pipeline cases (tests/common's `pipeline_candidates`: the shipped default, three
//! pipelined teams of three with park and small, forced through each default entry point,
//! and one such team): multi-block inputs (`pipeline_corpus`), some edits aimed at a later
//! block's header and tables or the stream's end, and some left valid. Each is held to the
//! plain parallel decoder exactly (the bytes before any error, and the error's kind, block
//! and bit) as well as to libbzip2, and counted as reaching the pipeline when a leader took
//! a job while its helpers inverted another block (`pipeline_counts`).
//!
//! The service cases (MODE service; tests/common's `service_candidates`: the service core
//! as the default at 10 threads on its target, through each default entry point with the
//! machine's facts substituted, and explicit shapes): the pipeline cases' inputs and edits,
//! held to the plain parallel decoder and libbzip2 the same way, and counted from the
//! service core's own counts, read only after the completion fence (every hub thread
//! ended): cases with a block inverted on a team's pool, with a block finished, and with
//! more blocks prepared (finished) than the decoder has front (back) sets, so those sets
//! were reused.
//!
//! The team cases (MODE teams): the plain teams, `bwt::Cooperative`, forced by their plan
//! (`StreamDecoder::planned`: no default selects them below 6 physical cores, so no other
//! mode runs them on a small machine). The pipeline cases' inputs and edits, held to the
//! plain parallel decoder and libbzip2 the same way. Each case's blocks are also read here,
//! apart from the decoder, and counted by the route the decoder takes them by, which is a
//! function of the block alone: by its run records on the team's pool (a block
//! `runs::takes_runs` admits, of `bwt::MIN_COOP` rows or more: `Cooperative::invert_runs`'s
//! fill by shares and walk backward), by its records on one core (an admitted block below
//! that), or by its column either way.
//!
//! Usage: fuzz SECONDS [SEED] [OUT_DIR for the inputs of any failure, or -] [MODE]
//! MODE: mixed (the default: every 8th case a pipeline case), classic, pipeline, service,
//! teams, cells (forced cells plus production admission; reach is asserted), or read-api
//! (differential fuzzing of `BzReader` streaming APIs across sequential and parallel modes).

#[path = "../tests/common/mod.rs"]
mod common;

use common::*;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let secs: u64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(60);
    let seed: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(1);
    let out_dir = args.get(3).cloned().filter(|d| d != "-");
    let mode = args.get(4).map_or("mixed", |s| s.as_str());
    if mode == "cells" {
        cells_fuzz(secs, seed, out_dir);
        return;
    }
    if mode == "read-api" {
        read_api_fuzz(secs, seed, out_dir);
        return;
    }
    let every = match mode {
        "mixed" => 8,
        "classic" => 0,
        "pipeline" | "service" | "teams" => 1,
        m => panic!("MODE is mixed, classic, pipeline, service, teams, cells or read-api, not {m}"),
    };
    let service = mode == "service";
    let teams = mode == "teams";
    let mut rng = Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);

    let mut corpus: Vec<Vec<u8>> = Vec::new();
    for (_, data) in samples(&mut rng) {
        let small = &data[..data.len().min(150_000)];
        for level in [1, 9] {
            corpus.push(compress(small, level));
        }
    }
    corpus.push(
        [
            compress(b"one", 9),
            compress(b"", 2),
            compress(&rng.bytes(5000), 1),
        ]
        .concat(),
    );
    for n in [5usize, 300, 70_000] {
        let ll: Vec<u8> = (0..n).map(|_| b"abc"[rng.below(3) as usize]).collect();
        let p = rng.below(n as u64) as u32;
        let z = craft(9, &[Spec::of(ll, p)], None);
        if oracle(&z).is_ok() {
            corpus.push(z);
        }
    }
    let cands = candidates();
    let pipes = pipeline_candidates();
    let pipe_corpus: Vec<(Vec<u8>, Vec<u64>)> = if every == 0 {
        Vec::new()
    } else {
        pipeline_corpus(&mut rng)
            .into_iter()
            .map(|(_, z)| {
                let starts = block_starts(&z);
                (z, starts)
            })
            .collect()
    };
    let mut pipe_stats = vec![PipeStats::default(); pipes.len()];
    let svcs = service_candidates();
    let mut svc_stats = vec![SvcStats::default(); svcs.len()];
    let team_cands = team_candidates();
    let mut team_stats = vec![TeamStats::default(); team_cands.len()];
    let deadline = Instant::now() + Duration::from_secs(secs);
    let (mut cases, mut bad) = (0u64, 0u64);
    let mut outcomes: BTreeMap<String, u64> = BTreeMap::new();
    while Instant::now() < deadline {
        if teams {
            cases += 1;
            let i = cases as usize % team_cands.len();
            let outcome = team_case(
                &team_cands[i],
                &mut team_stats[i],
                &pipe_corpus,
                &corpus,
                &mut rng,
                &out_dir,
                cases,
                &mut bad,
            );
            *outcomes.entry(format!("teams: {outcome}")).or_default() += 1;
            continue;
        }
        if service {
            cases += 1;
            let i = cases as usize % svcs.len();
            let outcome = service_case(
                &svcs[i],
                &mut svc_stats[i],
                &pipe_corpus,
                &corpus,
                &mut rng,
                &out_dir,
                cases,
                &mut bad,
            );
            *outcomes.entry(format!("service: {outcome}")).or_default() += 1;
            continue;
        }
        if every != 0 && (cases + 1) % every == 0 {
            cases += 1;
            let i = (cases / every) as usize % pipes.len();
            let outcome = pipeline_case(
                &pipes[i],
                &mut pipe_stats[i],
                &pipe_corpus,
                &corpus,
                &mut rng,
                &out_dir,
                cases,
                &mut bad,
            );
            *outcomes.entry(format!("pipeline: {outcome}")).or_default() += 1;
            continue;
        }
        let base = &corpus[rng.below(corpus.len() as u64) as usize];
        let mut t = base.clone();
        let edits = 1 + rng.below(4);
        for _ in 0..edits {
            mutate(&mut t, &corpus, &mut rng, &near_start);
        }
        cases += 1;
        let want = oracle(&t);
        // (each candidate in turn; tests/common's last, the parallel one, is slower to
        // start, so it takes only every 16th case)
        let c = if cases % 16 == 0 {
            &cands[cands.len() - 1]
        } else {
            &cands[cases as usize % (cands.len() - 1).max(1)]
        };
        let got = match try_decode(c.as_ref(), &t) {
            Ok(r) => r,
            Err(_) => {
                bad += 1;
                report(&out_dir, &t, cases, &format!("{}: panic", c.name()));
                continue;
            }
        };
        let outcome = match (&want, &got) {
            (Ok(a), Ok(b)) if a == b => "both decode, same bytes".to_string(),
            (Ok(_), Ok(_)) => {
                bad += 1;
                report(
                    &out_dir,
                    &t,
                    cases,
                    &format!("{}: different bytes", c.name()),
                );
                "DIFFERENT BYTES".into()
            }
            (Err(_), Ok(_)) => {
                bad += 1;
                report(
                    &out_dir,
                    &t,
                    cases,
                    &format!("{}: libbzip2 fails, this decodes", c.name()),
                );
                "LIBBZIP2 FAILS, THIS DECODES".into()
            }
            (Err(_), Err(e)) => format!("both fail ({e})"),
            (Ok(_), Err(e)) => format!("libbzip2 decodes, this refuses ({e})"),
        };
        *outcomes.entry(outcome).or_default() += 1;
    }
    println!("{cases} cases in {secs} s (seed {seed}, mode {mode}), {bad} failures");
    for (o, n) in &outcomes {
        println!("{n:>9}  {o}");
    }
    if teams {
        println!(
            "team cases: candidate, cases; cases with a block by records on the team's pool, \
             by records on one core, by the column on the pool, by the column on one core; \
             cases with an error; then the blocks by each route, and the blocks whose front \
             stage fails, admitted to the records and not"
        );
        for (c, st) in team_cands.iter().zip(&team_stats) {
            println!(
                "{:>9}  {}: records pooled {}, records alone {}, column pooled {}, column \
                 alone {}, errors {}; blocks {} / {} / {} / {}; front errors {} / {}",
                st.cases,
                c.name,
                st.with[0],
                st.with[1],
                st.with[2],
                st.with[3],
                st.errors,
                st.blocks[0],
                st.blocks[1],
                st.blocks[2],
                st.blocks[3],
                st.front_errors[0],
                st.front_errors[1]
            );
        }
    } else if service {
        println!(
            "service cases (counted after the completion fence): candidate, cases, with a \
             block on a team's pool, with a block finished, with front sets reused, with \
             back sets reused, with an error"
        );
        for (c, st) in svcs.iter().zip(&svc_stats) {
            println!(
                "{:>9}  {}: pooled {}, finished {}, fronts reused {}, backs reused {}, errors {}",
                st.cases,
                c.name(),
                st.pooled,
                st.finished,
                st.front_reuse,
                st.back_reuse,
                st.errors
            );
        }
    } else if every != 0 {
        println!(
            "pipeline cases: candidate, cases, cases reaching the pipeline (a job taken \
             overlapped) of those countable, cases with an overlapped job's error, \
             overlapped jobs in all"
        );
        for (p, st) in pipes.iter().zip(&pipe_stats) {
            let reach = if st.countable == 0 {
                "not countable (the decoder is not in reach; the constructor is the counted one's)"
                    .to_string()
            } else {
                format!(
                    "{} of {} reached, {} with an overlapped error, {} overlapped jobs",
                    st.reached, st.countable, st.overlap_error_cases, st.overlapped_jobs
                )
            };
            println!("{:>9}  {}: {reach}", st.cases, p.name());
        }
    }
    std::process::exit(if bad == 0 { 0 } else { 1 });
}

/// A pipelined candidate's counts over the run
#[derive(Clone, Default)]
struct PipeStats {
    cases: u64,
    countable: u64,
    reached: u64,
    overlap_error_cases: u64,
    overlapped_jobs: u64,
}

/// A service candidate's counts over the run (cases, each counted once)
#[derive(Clone, Default)]
struct SvcStats {
    cases: u64,
    pooled: u64,
    finished: u64,
    front_reuse: u64,
    back_reuse: u64,
    errors: u64,
}

/// A plain-team decoder forced by its plan: `teams` teams of `k`, on kernels `kernels`
struct TeamCand {
    name: String,
    teams: usize,
    k: usize,
    kernels: mibz2::Kernels,
}

/// The plain teams to fuzz: each team size `StreamDecoder::planned` runs (2, 3, 4), one
/// team and two, and one on the portable kernels (the scalar front and fill)
fn team_candidates() -> Vec<TeamCand> {
    let detect = mibz2::Kernels::detect();
    let mut v: Vec<TeamCand> = [(1, 2), (2, 2), (1, 3), (1, 4)]
        .into_iter()
        .map(|(teams, k)| TeamCand {
            name: format!("{teams} plain team(s) of {k}"),
            teams,
            k,
            kernels: detect,
        })
        .collect();
    v.push(TeamCand {
        name: "1 plain team of 3, scalar kernels".into(),
        teams: 1,
        k: 3,
        kernels: mibz2::Kernels::scalar(),
    });
    v
}

/// A team candidate's counts over the run: the cases, those with a block by each route (by
/// records on the pool, by records alone, by the column on the pool, by the column alone),
/// those with an error, the blocks by each route, and the blocks whose front stage fails
/// (its move-to-front's error, or a primary index past the block): admitted ones, where
/// the records' front is the one to fail, and the others
#[derive(Clone, Default)]
struct TeamStats {
    cases: u64,
    with: [u64; 4],
    errors: u64,
    blocks: [u64; 4],
    front_errors: [u64; 2],
}

/// The blocks of `data` that scan and whose move-to-front stage succeeds, counted by the
/// route a plain team takes each by (`TeamStats`'s order), up to the input's first error:
/// read here, with the decoder's own selector and bound, not reported by the decoder
fn team_routes(data: &[u8]) -> ([u64; 4], [u64; 2]) {
    use mibz2::stream::{Event, Scanner, SliceSource};
    let (mut by, mut front_errors) = ([0u64; 4], [0u64; 2]);
    let mut sc = Scanner::new(SliceSource(data));
    let (mut ll, mut counts) = (Vec::new(), [0u32; 256]);
    let mut syms = Vec::new();
    while let Ok(Event::Block { symbols: b, .. }) = sc.next(std::mem::take(&mut syms)) {
        let records = mibz2::runs::takes_runs(&b);
        let n = match mibz2::mtf::mtf(&b, &mut ll, &mut counts, mibz2::Kernels::scalar()) {
            Ok(n) if (b.orig_ptr as usize) < n => n,
            _ => {
                front_errors[!records as usize] += 1;
                break;
            }
        };
        let pooled = n >= mibz2::bwt::MIN_COOP;
        by[match (records, pooled) {
            (true, true) => 0,
            (true, false) => 1,
            (false, true) => 2,
            (false, false) => 3,
        }] += 1;
        syms = b.syms;
    }
    (by, front_errors)
}

/// One team case: as `service_case`, for a plain-team candidate
#[allow(clippy::too_many_arguments)]
fn team_case(
    p: &TeamCand,
    st: &mut TeamStats,
    pipe_corpus: &[(Vec<u8>, Vec<u64>)],
    corpus: &[Vec<u8>],
    rng: &mut Rng,
    out_dir: &Option<String>,
    case: u64,
    bad: &mut u64,
) -> String {
    use mibz2::parallel::Plan;
    let (base, starts) = &pipe_corpus[rng.below(pipe_corpus.len() as u64) as usize];
    let t = edited(base, starts, corpus, rng);
    st.cases += 1;
    let want = oracle(&t);
    let (plain_out, plain_res) = plain_parallel(&t);
    let run = || {
        let plan = Plan::Teams {
            teams: p.teams,
            k: p.k,
        };
        let dec = mibz2::StreamDecoder::planned(plan, 2 * p.teams, p.kernels);
        drive(&dec, &t, 1 << 20, 1 << 16)
    };
    let (out, res) = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)) {
        Ok(r) => r,
        Err(_) => {
            *bad += 1;
            report(out_dir, &t, case, &format!("{}: panic", p.name));
            return "PANIC".into();
        }
    };
    let (by, front_errors) = team_routes(&t);
    for (i, &n) in by.iter().enumerate() {
        st.with[i] += (n > 0) as u64;
        st.blocks[i] += n;
    }
    st.front_errors[0] += front_errors[0];
    st.front_errors[1] += front_errors[1];
    st.errors += res.is_err() as u64;
    if res != plain_res || out != plain_out {
        *bad += 1;
        report(
            out_dir,
            &t,
            case,
            &format!(
                "{}: not the plain decoder's: {:?} after {} bytes, the plain {:?} after {}",
                p.name,
                res,
                out.len(),
                plain_res,
                plain_out.len()
            ),
        );
        return "NOT THE PLAIN DECODER'S BYTES OR ERROR".into();
    }
    match (&want, &res) {
        (Ok(a), Ok(())) if *a == out => "both decode, same bytes".into(),
        (Ok(_), Ok(())) => {
            *bad += 1;
            report(out_dir, &t, case, &format!("{}: different bytes", p.name));
            "DIFFERENT BYTES".into()
        }
        (Err(_), Ok(())) => {
            *bad += 1;
            let why = format!("{}: libbzip2 fails, this decodes", p.name);
            report(out_dir, &t, case, &why);
            "LIBBZIP2 FAILS, THIS DECODES".into()
        }
        (Err(_), Err(e)) => format!("both fail ({}), as the plain decoder", kind_name(e)),
        (Ok(_), Err(e)) => format!(
            "libbzip2 decodes, this refuses ({}), as the plain decoder",
            kind_name(e)
        ),
    }
}

/// One service case: as `pipeline_case`, for a service candidate
#[allow(clippy::too_many_arguments)]
fn service_case(
    p: &Serviced,
    st: &mut SvcStats,
    pipe_corpus: &[(Vec<u8>, Vec<u64>)],
    corpus: &[Vec<u8>],
    rng: &mut Rng,
    out_dir: &Option<String>,
    case: u64,
    bad: &mut u64,
) -> String {
    let (base, starts) = &pipe_corpus[rng.below(pipe_corpus.len() as u64) as usize];
    let t = edited(base, starts, corpus, rng);
    st.cases += 1;
    let want = oracle(&t);
    let (plain_out, plain_res) = plain_parallel(&t);
    let got = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| p.run(&t))) {
        Ok(r) => r,
        Err(_) => {
            *bad += 1;
            report(out_dir, &t, case, &format!("{}: panic", p.name()));
            return "PANIC".into();
        }
    };
    let c = got.counts;
    st.pooled += (c.pooled > 0) as u64;
    st.finished += (c.finished > 0) as u64;
    st.front_reuse += (c.prepared > got.fronts) as u64;
    st.back_reuse += (c.finished > got.backs) as u64;
    st.errors += got.res.is_err() as u64;
    let same_as_plain =
        got.res == plain_res && (got.out == plain_out || (!p.partial() && got.res.is_err()));
    if !same_as_plain {
        *bad += 1;
        report(
            out_dir,
            &t,
            case,
            &format!(
                "{}: not the plain decoder's: {:?} after {} bytes, the plain {:?} after {}",
                p.name(),
                got.res,
                got.out.len(),
                plain_res,
                plain_out.len()
            ),
        );
        return "NOT THE PLAIN DECODER'S BYTES OR ERROR".into();
    }
    match (&want, &got.res) {
        (Ok(a), Ok(())) if *a == got.out => "both decode, same bytes".into(),
        (Ok(_), Ok(())) => {
            *bad += 1;
            report(out_dir, &t, case, &format!("{}: different bytes", p.name()));
            "DIFFERENT BYTES".into()
        }
        (Err(_), Ok(())) => {
            *bad += 1;
            let why = format!("{}: libbzip2 fails, this decodes", p.name());
            report(out_dir, &t, case, &why);
            "LIBBZIP2 FAILS, THIS DECODES".into()
        }
        (Err(_), Err(e)) => format!("both fail ({}), as the plain decoder", kind_name(e)),
        (Ok(_), Err(e)) => format!(
            "libbzip2 decodes, this refuses ({}), as the plain decoder",
            kind_name(e)
        ),
    }
}

/// A multi-block input, edited as the pipeline and service cases edit it: one case in
/// eight valid; else one or two edits, aimed at a block's start (its header, tables and
/// first symbols: a block after the first where there is one, so that the blocks before
/// it are in flight), at the stream's end, or anywhere
fn edited(base: &[u8], starts: &[u64], corpus: &[Vec<u8>], rng: &mut Rng) -> Vec<u8> {
    let mut t = base.to_vec();
    let later = if starts.len() > 1 {
        &starts[1..]
    } else {
        starts
    };
    let edits = if rng.below(8) == 0 {
        0
    } else {
        1 + rng.below(2)
    };
    let pick = |rng: &mut Rng, n: usize| match rng.below(3) {
        0 if !later.is_empty() => {
            let s = later[rng.below(later.len() as u64) as usize] / 8;
            (s as usize + rng.below(120) as usize).min(n - 1)
        }
        1 => n - 1 - (rng.below(16) as usize).min(n - 1),
        _ => rng.below(n as u64) as usize,
    };
    for _ in 0..edits {
        mutate(&mut t, corpus, rng, &pick);
    }
    t
}

/// One pipeline case: a multi-block input, edited (or not), decoded by `p`, by the plain
/// parallel decoder and by libbzip2; the outcome's class
#[allow(clippy::too_many_arguments)]
fn pipeline_case(
    p: &Pipelined,
    st: &mut PipeStats,
    pipe_corpus: &[(Vec<u8>, Vec<u64>)],
    corpus: &[Vec<u8>],
    rng: &mut Rng,
    out_dir: &Option<String>,
    case: u64,
    bad: &mut u64,
) -> String {
    let (base, starts) = &pipe_corpus[rng.below(pipe_corpus.len() as u64) as usize];
    let mut t = base.clone();
    // (one case in eight valid; else one or two edits, aimed at a block's start (its
    // header, tables and first symbols: a block after the first where there is one, so
    // that the blocks before it are in flight), at the stream's end, or anywhere)
    let later = if starts.len() > 1 {
        &starts[1..]
    } else {
        &starts[..]
    };
    let edits = if rng.below(8) == 0 {
        0
    } else {
        1 + rng.below(2)
    };
    let pick = |rng: &mut Rng, n: usize| match rng.below(3) {
        0 if !later.is_empty() => {
            let s = later[rng.below(later.len() as u64) as usize] / 8;
            (s as usize + rng.below(120) as usize).min(n - 1)
        }
        1 => n - 1 - (rng.below(16) as usize).min(n - 1),
        _ => rng.below(n as u64) as usize,
    };
    for _ in 0..edits {
        mutate(&mut t, corpus, rng, &pick);
    }
    st.cases += 1;
    let want = oracle(&t);
    let (plain_out, plain_res) = plain_parallel(&t);
    let got = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| p.run(&t))) {
        Ok(r) => r,
        Err(_) => {
            *bad += 1;
            report(out_dir, &t, case, &format!("{}: panic", p.name()));
            return "PANIC".into();
        }
    };
    if let Some((jobs, errs)) = got.counts {
        st.countable += 1;
        st.reached += (jobs > 0) as u64;
        st.overlap_error_cases += (errs > 0) as u64;
        st.overlapped_jobs += jobs;
    }
    let same_as_plain =
        got.res == plain_res && (got.out == plain_out || (!p.partial() && got.res.is_err()));
    if !same_as_plain {
        *bad += 1;
        report(
            out_dir,
            &t,
            case,
            &format!(
                "{}: not the plain decoder's: {:?} after {} bytes, the plain {:?} after {}",
                p.name(),
                got.res,
                got.out.len(),
                plain_res,
                plain_out.len()
            ),
        );
        return "NOT THE PLAIN DECODER'S BYTES OR ERROR".into();
    }
    match (&want, &got.res) {
        (Ok(a), Ok(())) if *a == got.out => "both decode, same bytes".into(),
        (Ok(_), Ok(())) => {
            *bad += 1;
            report(out_dir, &t, case, &format!("{}: different bytes", p.name()));
            "DIFFERENT BYTES".into()
        }
        (Err(_), Ok(())) => {
            *bad += 1;
            let why = format!("{}: libbzip2 fails, this decodes", p.name());
            report(out_dir, &t, case, &why);
            "LIBBZIP2 FAILS, THIS DECODES".into()
        }
        (Err(_), Err(e)) => format!("both fail ({}), as the plain decoder", kind_name(e)),
        (Ok(_), Err(e)) => format!(
            "libbzip2 decodes, this refuses ({}), as the plain decoder",
            kind_name(e)
        ),
    }
}

/// An edit's position in n bytes: mostly near the start (the headers and tables, where the
/// checks are)
fn near_start(rng: &mut Rng, n: usize) -> usize {
    if rng.below(2) == 0 {
        rng.below(n.min(400) as u64) as usize
    } else {
        rng.below(n as u64) as usize
    }
}

/// One edit of `t`, at positions `pos` picks (of `t.len()`, at least 1)
fn mutate(
    t: &mut Vec<u8>,
    corpus: &[Vec<u8>],
    rng: &mut Rng,
    pos: &dyn Fn(&mut Rng, usize) -> usize,
) {
    if t.is_empty() {
        t.push(rng.next() as u8);
        return;
    }
    match rng.below(8) {
        0..=2 => {
            let i = pos(rng, t.len());
            t[i] ^= 1 << rng.below(8);
        }
        3 => {
            let i = pos(rng, t.len());
            t[i] = [0, 0xff, 0x7f, 0x80, rng.next() as u8][rng.below(5) as usize];
        }
        4 => {
            let n = rng.below(t.len() as u64 + 1) as usize;
            t.truncate(n);
        }
        5 => {
            let i = pos(rng, t.len());
            let n = 1 + rng.below(8) as usize;
            for _ in 0..n {
                t.insert(i.min(t.len()), rng.next() as u8);
            }
        }
        6 => {
            let i = pos(rng, t.len());
            let n = (1 + rng.below(8) as usize).min(t.len() - i);
            t.drain(i..i + n);
        }
        _ => {
            let o = &corpus[rng.below(corpus.len() as u64) as usize];
            let i = rng.below(t.len() as u64) as usize;
            let j = rng.below(o.len() as u64) as usize;
            t.truncate(i);
            t.extend_from_slice(&o[j..]);
        }
    }
}

fn report(dir: &Option<String>, t: &[u8], case: u64, why: &str) {
    eprintln!("case {case}: {why}");
    if let Some(d) = dir {
        let _ = std::fs::create_dir_all(d);
        let _ = std::fs::write(format!("{d}/case-{case}.bz2"), t);
    }
}

fn cells_fuzz(secs: u64, seed: u64, out_dir: Option<String>) {
    use mibz2::bwt::CellsCounts;
    let mut rng = Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
    let mut corpus = cells::witnesses();
    for (_, bytes) in samples(&mut rng) {
        corpus.push(compress(&bytes[..bytes.len().min(150_000)], 9));
    }
    let (mut prod, mut forced) = (CellsCounts::default(), CellsCounts::default());
    let mut cases = 0;
    // Mandatory witnesses run even for a zero-second smoke check.
    for z in &corpus {
        let (p, f) = cells::check(z, mibz2::Kernels::detect());
        cells::add(&mut prod, p);
        cells::add(&mut forced, f);
        cases += 1;
    }
    cells::assert_reach(prod, forced);
    let deadline = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < deadline {
        let mut z = if cases % 3 == 0 {
            let n = 1 + rng.below(1000) as usize;
            let alphabet = 1 + rng.below(256);
            let ll = (0..n).map(|_| rng.below(alphabet) as u8).collect();
            craft(9, &[Spec::of(ll, rng.below(n as u64) as u32)], None)
        } else {
            corpus[rng.below(corpus.len() as u64) as usize].clone()
        };
        if cases % 4 != 0 {
            mutate(&mut z, &corpus, &mut rng, &near_start);
        }
        cases += 1;
        let k = if cases % 2 == 0 {
            mibz2::Kernels::scalar()
        } else {
            mibz2::Kernels::detect()
        };
        match std::panic::catch_unwind(|| cells::check(&z, k)) {
            Ok((p, f)) => {
                cells::add(&mut prod, p);
                cells::add(&mut forced, f);
            }
            Err(_) => {
                report(&out_dir, &z, cases, "cells differential failure");
                panic!("cells case {cases}, seed {seed}");
            }
        }
    }
    cells::assert_reach(prod, forced);
    println!("{cases} cells cases, seed {seed}, production {prod:?}, forced {forced:?}");
}

/// A `Read` wrapper delivering small chunks and occasional `Interrupted` errors to stress
/// `BzReader`'s `ReadSource::view`, `read_full`, and parallel feeder thread.
struct ShortReader {
    data: Vec<u8>,
    pos: usize,
    chunk: usize,
    interrupt_every: usize,
    calls: usize,
}

impl ShortReader {
    fn new(data: Vec<u8>, chunk: usize, interrupt_every: usize) -> Self {
        Self {
            data,
            pos: 0,
            chunk: chunk.max(1),
            interrupt_every,
            calls: 0,
        }
    }
}

impl std::io::Read for ShortReader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.calls += 1;
        if self.interrupt_every > 0 && self.calls % self.interrupt_every == 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::Interrupted,
                "injected interrupt",
            ));
        }
        let avail = self.data.len() - self.pos;
        if avail == 0 || buf.is_empty() {
            return Ok(0);
        }
        let n = avail.min(self.chunk).min(buf.len());
        buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}

fn unwrap_mibz2_kind(err: std::io::Error) -> Result<mibz2::ErrorKind, String> {
    if err.kind() != std::io::ErrorKind::InvalidData {
        return Err(format!("expected io::ErrorKind::InvalidData, got {err:?}"));
    }
    let inner = err
        .into_inner()
        .ok_or_else(|| "missing inner mibz2::Error".to_string())?;
    let e = inner
        .downcast::<mibz2::Error>()
        .map_err(|_| "inner error was not mibz2::Error".to_string())?;
    Ok(e.kind)
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct StreamResult {
    bytes: Vec<u8>,
    err_kind: Option<mibz2::ErrorKind>,
}

/// Exercise one `BzReader` with a selected streaming API pattern and verify sticky-error
/// semantics on any error.
fn drive_reader<R: std::io::Read>(
    r: &mut mibz2::BzReader<R>,
    pattern: u64,
    rng_seed: u64,
) -> Result<StreamResult, String> {
    use std::io::{BufRead, Read};
    let mut prng = Rng(rng_seed | 1);
    match pattern {
        // 0: read_to_end into empty Vec
        0 => {
            let mut out = Vec::new();
            match r.read_to_end(&mut out) {
                Ok(n) => {
                    if n != out.len() {
                        return Err(format!("read_to_end returned {n}, buf len {}", out.len()));
                    }
                    Ok(StreamResult {
                        bytes: out,
                        err_kind: None,
                    })
                }
                Err(e) => {
                    let kind = unwrap_mibz2_kind(e)?;
                    assert_sticky_err(r, &kind)?;
                    Ok(StreamResult {
                        bytes: out,
                        err_kind: Some(kind),
                    })
                }
            }
        }
        // 1: read_to_end into pre-populated Vec (prefix must remain untouched)
        1 => {
            let prefix = b"PRE-POP:";
            let mut out = Vec::with_capacity(prefix.len() + (prng.below(64) as usize));
            out.extend_from_slice(prefix);
            match r.read_to_end(&mut out) {
                Ok(n) => {
                    if &out[..prefix.len()] != prefix {
                        return Err("pre-populated Vec prefix corrupted on Ok".into());
                    }
                    let appended = out[prefix.len()..].to_vec();
                    if n != appended.len() {
                        return Err(format!(
                            "pre-populated read_to_end returned {n}, appended {}",
                            appended.len()
                        ));
                    }
                    Ok(StreamResult {
                        bytes: appended,
                        err_kind: None,
                    })
                }
                Err(e) => {
                    if out.len() < prefix.len() || &out[..prefix.len()] != prefix {
                        return Err("pre-populated Vec prefix corrupted on Err".into());
                    }
                    let appended = out[prefix.len()..].to_vec();
                    let kind = unwrap_mibz2_kind(e)?;
                    assert_sticky_err(r, &kind)?;
                    Ok(StreamResult {
                        bytes: appended,
                        err_kind: Some(kind),
                    })
                }
            }
        }
        // 2: random partial Read::read calls (including 0-byte read) followed by read_to_end drain
        2 => {
            let mut out = Vec::new();
            let mut empty = [];
            if let Err(e) = r.read(&mut empty) {
                let kind = unwrap_mibz2_kind(e)?;
                assert_sticky_err(r, &kind)?;
                return Ok(StreamResult {
                    bytes: out,
                    err_kind: Some(kind),
                });
            }
            let steps = 1 + prng.below(5);
            for _ in 0..steps {
                let sz = [1, 7, 64, 4093, 65_537][prng.below(5) as usize];
                let mut tmp = vec![0u8; sz];
                match r.read(&mut tmp) {
                    Ok(0) => {
                        return Ok(StreamResult {
                            bytes: out,
                            err_kind: None,
                        });
                    }
                    Ok(n) => out.extend_from_slice(&tmp[..n]),
                    Err(e) => {
                        let kind = unwrap_mibz2_kind(e)?;
                        assert_sticky_err(r, &kind)?;
                        return Ok(StreamResult {
                            bytes: out,
                            err_kind: Some(kind),
                        });
                    }
                }
            }
            let before = out.len();
            match r.read_to_end(&mut out) {
                Ok(n) => {
                    if n != out.len() - before {
                        return Err(format!(
                            "partial+drain returned {n}, delta {}",
                            out.len() - before
                        ));
                    }
                    Ok(StreamResult {
                        bytes: out,
                        err_kind: None,
                    })
                }
                Err(e) => {
                    let kind = unwrap_mibz2_kind(e)?;
                    assert_sticky_err(r, &kind)?;
                    Ok(StreamResult {
                        bytes: out,
                        err_kind: Some(kind),
                    })
                }
            }
        }
        // 3: BufRead::fill_buf + partial consume loop mixed with read_to_end drain
        _ => {
            let mut out = Vec::new();
            let steps = 1 + prng.below(6);
            for _ in 0..steps {
                match r.fill_buf() {
                    Ok([]) => {
                        return Ok(StreamResult {
                            bytes: out,
                            err_kind: None,
                        });
                    }
                    Ok(chunk) => {
                        let take = if prng.below(3) == 0 {
                            chunk.len()
                        } else {
                            1 + (prng.below(chunk.len() as u64) as usize)
                        };
                        out.extend_from_slice(&chunk[..take]);
                        r.consume(take);
                    }
                    Err(e) => {
                        let kind = unwrap_mibz2_kind(e)?;
                        assert_sticky_err(r, &kind)?;
                        return Ok(StreamResult {
                            bytes: out,
                            err_kind: Some(kind),
                        });
                    }
                }
            }
            let before = out.len();
            match r.read_to_end(&mut out) {
                Ok(n) => {
                    if n != out.len() - before {
                        return Err(format!(
                            "fill_buf+drain returned {n}, delta {}",
                            out.len() - before
                        ));
                    }
                    Ok(StreamResult {
                        bytes: out,
                        err_kind: None,
                    })
                }
                Err(e) => {
                    let kind = unwrap_mibz2_kind(e)?;
                    assert_sticky_err(r, &kind)?;
                    Ok(StreamResult {
                        bytes: out,
                        err_kind: Some(kind),
                    })
                }
            }
        }
    }
}

fn assert_sticky_err<R: std::io::Read>(
    r: &mut mibz2::BzReader<R>,
    first_kind: &mibz2::ErrorKind,
) -> Result<(), String> {
    use std::io::{BufRead, Read};
    let mut extra = Vec::new();
    match r.read_to_end(&mut extra) {
        Ok(n) => {
            return Err(format!(
                "sticky read_to_end succeeded with {n} bytes after {first_kind:?}"
            ));
        }
        Err(e) => {
            let k2 = unwrap_mibz2_kind(e)?;
            if !extra.is_empty() {
                return Err(format!(
                    "sticky read_to_end appended {} bytes after {first_kind:?}",
                    extra.len()
                ));
            }
            if &k2 != first_kind {
                return Err(format!(
                    "sticky read_to_end changed kind from {first_kind:?} to {k2:?}"
                ));
            }
        }
    }
    match r.fill_buf() {
        Ok(b) => Err(format!(
            "sticky fill_buf returned Ok({} bytes) after {first_kind:?}",
            b.len()
        )),
        Err(e) => {
            let k3 = unwrap_mibz2_kind(e)?;
            if &k3 != first_kind {
                return Err(format!(
                    "sticky fill_buf changed kind from {first_kind:?} to {k3:?}"
                ));
            }
            Ok(())
        }
    }
}

/// Verify `BzReader::read_to_string` on both empty and pre-populated Strings, including
/// clean rollback to `orig_len` on invalid UTF-8 or corrupt streams.
fn check_read_to_string<R: std::io::Read>(
    mut make_reader: impl FnMut() -> mibz2::BzReader<R>,
    want: &Result<Vec<u8>, mibz2::Error>,
) -> Result<(), String> {
    use std::io::Read;
    for prefix in ["", "KEEP-UTF8-é:"] {
        let mut r = make_reader();
        let mut s = String::from(prefix);
        match (want, r.read_to_string(&mut s)) {
            (Ok(expected), Ok(n)) => {
                let want_str = std::str::from_utf8(expected)
                    .map_err(|_| "read_to_string succeeded on invalid UTF-8 bytes".to_string())?;
                if n != want_str.len() {
                    return Err(format!(
                        "read_to_string returned {n}, expected {}",
                        want_str.len()
                    ));
                }
                if !s.starts_with(prefix) || &s[prefix.len()..] != want_str {
                    return Err("read_to_string content mismatch".into());
                }
            }
            (Ok(expected), Err(e)) => {
                if std::str::from_utf8(expected).is_ok() {
                    return Err(format!("read_to_string failed on valid UTF-8: {e:?}"));
                }
                if e.kind() != std::io::ErrorKind::InvalidData {
                    return Err(format!(
                        "invalid UTF-8 returned {:?}, expected InvalidData",
                        e.kind()
                    ));
                }
                if s != prefix {
                    return Err(format!(
                        "read_to_string did not roll back invalid UTF-8 (len {} vs {})",
                        s.len(),
                        prefix.len()
                    ));
                }
            }
            (Err(we), Ok(n)) => {
                return Err(format!(
                    "read_to_string succeeded ({n} bytes) when decode failed with {we:?}"
                ));
            }
            (Err(we), Err(e)) => {
                if s != prefix {
                    return Err(format!(
                        "read_to_string did not roll back on stream error (len {} vs {})",
                        s.len(),
                        prefix.len()
                    ));
                }
                let got_kind = unwrap_mibz2_kind(e)?;
                if got_kind != we.kind {
                    return Err(format!(
                        "read_to_string error kind {got_kind:?} != decode {:?}",
                        we.kind
                    ));
                }
            }
        }
    }
    Ok(())
}

fn read_api_fuzz(secs: u64, seed: u64, out_dir: Option<String>) {
    use mibz2::bwt::OpenCells;
    use mibz2::{BzReader, Kernels};
    use std::io::Cursor;

    let mut rng = Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
    // Empty streams, UTF-8 text, non-UTF-8 binary, run-heavy, multi-stream, crafted bad CRC
    let mut corpus: Vec<Vec<u8>> = vec![
        compress(b"", 1),
        compress(b"", 9),
        compress("café 日本語 line\n".repeat(3_000).as_bytes(), 1),
        compress(
            &[b"valid-utf8-prefix ".as_slice(), &[0xff, 0xfe, 0x80, 0xc3]].concat(),
            1,
        ),
    ];
    for (_, data) in samples(&mut rng) {
        let small = &data[..data.len().min(150_000)];
        for level in [1, 9] {
            corpus.push(compress(small, level));
        }
    }
    corpus.push(
        [
            compress("stream-one\n".repeat(1_500).as_bytes(), 1),
            compress(b"", 1),
            compress("stream-two — Ω\n".repeat(2_000).as_bytes(), 9),
        ]
        .concat(),
    );
    // Multi-block stream with valid block 0 + bad CRC block 1
    {
        let good = compress(&rng.bytes(110_000), 1);
        let ll: Vec<u8> = (0..30_000u32).map(|i| (i * 13 % 251) as u8).collect();
        let mut bad_spec = Spec::of(ll, 7);
        bad_spec.crc = Some(0xDEAD_BEEF);
        corpus.push([good, craft(1, &[bad_spec], None)].concat());
    }
    let pipe_seeds: Vec<(Vec<u8>, Vec<u64>)> = pipeline_corpus(&mut rng)
        .into_iter()
        .map(|(_, z)| {
            let starts = block_starts(&z);
            (z, starts)
        })
        .collect();

    let deadline = Instant::now() + Duration::from_secs(secs);
    let (mut cases, mut bad) = (0u64, 0u64);
    let mut outcomes: BTreeMap<String, u64> = BTreeMap::new();
    let mut pattern_counts = [0u64; 4];
    let mut utf8_checks = 0u64;
    let mut short_reader_checks = 0u64;

    while Instant::now() < deadline {
        cases += 1;
        // 1 in 4 cases unmutated valid (including multi-stream & invalid-UTF-8 valid bz2),
        // 1 in 4 targeted multi-block mutation, 2 in 4 general mutation.
        let t = match cases % 4 {
            0 => corpus[rng.below(corpus.len() as u64) as usize].clone(),
            1 => {
                let (base, starts) = &pipe_seeds[rng.below(pipe_seeds.len() as u64) as usize];
                edited(base, starts, &corpus, &mut rng)
            }
            _ => {
                let mut z = corpus[rng.below(corpus.len() as u64) as usize].clone();
                let edits = 1 + rng.below(3);
                for _ in 0..edits {
                    mutate(&mut z, &corpus, &mut rng, &near_start);
                }
                z
            }
        };

        let want_bz2 = oracle(&t);
        let want_decode = mibz2::decode(&t);
        let pattern = rng.below(4);
        pattern_counts[pattern as usize] += 1;
        let sub_seed = rng.next();
        let use_short = cases % 3 == 0;
        let short_chunk = [1, 7, 137, 4096][rng.below(4) as usize];
        let interrupt_every = if use_short {
            [0, 3, 17][rng.below(3) as usize]
        } else {
            0
        };
        if use_short {
            short_reader_checks += 1;
        }

        let run_all = || -> Result<String, String> {
            // Sequential baseline (detect kernels)
            let seq_res = if use_short {
                let mut r =
                    BzReader::new(ShortReader::new(t.clone(), short_chunk, interrupt_every));
                drive_reader(&mut r, pattern, sub_seed)?
            } else {
                let mut r = BzReader::new(Cursor::new(t.clone()));
                drive_reader(&mut r, pattern, sub_seed)?
            };
            // Sequential scalar kernels
            let seq_scalar = {
                let mut r = BzReader::with_kernels(Cursor::new(t.clone()), Kernels::scalar());
                drive_reader(&mut r, (pattern + 1) % 4, sub_seed.wrapping_add(1))?
            };
            // Parallel default (cycling t = 1, 2, 4)
            let threads = [1usize, 2, 4][cases as usize % 3];
            let par_res = if use_short {
                let mut r = BzReader::parallel(
                    ShortReader::new(t.clone(), short_chunk, interrupt_every),
                    threads,
                );
                drive_reader(&mut r, pattern, sub_seed)?
            } else {
                let mut r = BzReader::parallel(Cursor::new(t.clone()), threads);
                drive_reader(&mut r, pattern, sub_seed)?
            };
            // Parallel OpenCells (directly stresses forward-anchor-lanes when feature-enabled)
            let open_res = {
                let open_t = if cases % 2 == 0 { 1 } else { 2 };
                let mut r = BzReader::parallel_workers_with::<OpenCells>(
                    Cursor::new(t.clone()),
                    open_t,
                    4 * open_t,
                    Kernels::detect(),
                );
                drive_reader(&mut r, (pattern + 2) % 4, sub_seed.wrapping_add(2))?
            };

            // Cross-reader exact parity (bytes AND ErrorKind!)
            if seq_res != seq_scalar {
                return Err(format!(
                    "seq vs seq_scalar diverged: {:?} (len {}) vs {:?} (len {})",
                    seq_res.err_kind,
                    seq_res.bytes.len(),
                    seq_scalar.err_kind,
                    seq_scalar.bytes.len()
                ));
            }
            if seq_res != par_res {
                return Err(format!(
                    "seq vs par({threads}) diverged: {:?} (len {}) vs {:?} (len {})",
                    seq_res.err_kind,
                    seq_res.bytes.len(),
                    par_res.err_kind,
                    par_res.bytes.len()
                ));
            }
            if seq_res != open_res {
                return Err(format!(
                    "seq vs open_cells diverged: {:?} (len {}) vs {:?} (len {})",
                    seq_res.err_kind,
                    seq_res.bytes.len(),
                    open_res.err_kind,
                    open_res.bytes.len()
                ));
            }

            // Parity with mibz2::decode
            match (&want_decode, &seq_res.err_kind) {
                (Ok(want_bytes), None) => {
                    if &seq_res.bytes != want_bytes {
                        return Err(format!(
                            "BzReader bytes (len {}) != decode (len {})",
                            seq_res.bytes.len(),
                            want_bytes.len()
                        ));
                    }
                }
                (Err(we), Some(gk)) => {
                    if gk != &we.kind {
                        return Err(format!(
                            "BzReader error kind {gk:?} != decode {:?}",
                            we.kind
                        ));
                    }
                }
                (Ok(_), Some(gk)) => {
                    return Err(format!("decode succeeded but BzReader failed with {gk:?}"));
                }
                (Err(we), None) => {
                    return Err(format!("decode failed with {we:?} but BzReader succeeded"));
                }
            }

            // Read::read_to_string rollback & UTF-8 parity on every 2nd case
            if cases % 2 == 0 {
                check_read_to_string(|| BzReader::new(Cursor::new(t.clone())), &want_decode)?;
                check_read_to_string(
                    || BzReader::parallel(Cursor::new(t.clone()), threads),
                    &want_decode,
                )?;
            }

            // Parity with C libbzip2 oracle
            match (&want_bz2, &seq_res.err_kind) {
                (Ok(a), None) if *a == seq_res.bytes => Ok("both decode, same bytes".into()),
                (Ok(_), None) => Err("DIFFERENT BYTES vs libbzip2".into()),
                (Err(_), None) => Err("LIBBZIP2 FAILS, THIS DECODES".into()),
                (Err(_), Some(k)) => {
                    let name = format!("{k:?}");
                    let short = name.split([' ', '{', '(']).next().unwrap_or("");
                    Ok(format!("both fail ({short})"))
                }
                (Ok(_), Some(k)) => {
                    let name = format!("{k:?}");
                    let short = name.split([' ', '{', '(']).next().unwrap_or("");
                    Ok(format!("libbzip2 decodes, this refuses ({short})"))
                }
            }
        };

        if cases % 2 == 0 {
            utf8_checks += 1;
        }
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(run_all)) {
            Ok(Ok(outcome)) => {
                *outcomes.entry(outcome).or_default() += 1;
            }
            Ok(Err(why)) => {
                bad += 1;
                report(&out_dir, &t, cases, &why);
                *outcomes.entry(format!("FAILURE: {why}")).or_default() += 1;
            }
            Err(_) => {
                bad += 1;
                report(&out_dir, &t, cases, "read-api: panic");
                *outcomes.entry("PANIC".into()).or_default() += 1;
            }
        }
    }

    println!(
        "{cases} read-api cases in {secs} s (seed {seed}, forward_lanes={}), {bad} failures",
        cfg!(feature = "forward-anchor-lanes")
    );
    println!(
        "patterns: read_to_end={}, prepop={}, partial+drain={}, fill_buf+drain={}; \
         read_to_string_cases={utf8_checks}, short_reader_cases={short_reader_checks}",
        pattern_counts[0], pattern_counts[1], pattern_counts[2], pattern_counts[3]
    );
    for (o, n) in &outcomes {
        println!("{n:>9}  {o}");
    }
    std::process::exit(if bad == 0 { 0 } else { 1 });
}
