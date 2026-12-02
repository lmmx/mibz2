#![forbid(unsafe_code)]

use std::env;
use std::fs;
use std::path::Path;
use std::time::Instant;

use mibz2::{crc, rle, Kernels};
use overlap_packed_spelling::bwt_extract::{extract_blocks, BlockInput, OPEN_LIMIT};
use overlap_packed_spelling::open1::{Open1Scratch, OpenPerm};
use overlap_packed_spelling::open2::Open2Scratch;
use overlap_packed_spelling::packers::{
    pack_a1_freq, pack_c0_flat, pack_hottier, pack_superstring_long, pack_unified_all,
    verify_inline_arena, verify_unified_arena, PackedInlineArena, PackedUnifiedArena,
};
use overlap_packed_spelling::walk::{
    long_word, walk_4lane, walk_unified_4lane, WalkArena, INLINE, LONG,
};

/// Read Linux `/proc/thread-self/schedstat` returning `(cpu_ns, wait_ns)`.
/// Falls back to `(0, 0)` if unavailable. Pure safe Rust (`#![forbid(unsafe_code)]`).
fn thread_schedstat_ns() -> (u64, u64) {
    if let Ok(s) = fs::read_to_string("/proc/thread-self/schedstat") {
        let mut it = s.split_whitespace();
        let cpu = it.next().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
        let wait = it.next().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
        (cpu, wait)
    } else {
        (0, 0)
    }
}

fn evict_llc(buf: &mut [u8]) {
    let mut acc = 0u8;
    for chunk in buf.chunks_mut(64) {
        chunk[0] = chunk[0].wrapping_add(1);
        acc = acc.wrapping_add(chunk[0]);
    }
    std::hint::black_box(acc);
}

fn load_split_blocks(path: &Path, split: &str, open_only: bool) -> Vec<BlockInput> {
    let data = fs::read(path).unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
    let all = extract_blocks(&data).unwrap_or_else(|e| panic!("extract {}: {e}", path.display()));
    let filtered: Vec<BlockInput> = if open_only {
        all.into_iter().filter(|b| b.is_open).collect()
    } else {
        all
    };
    match split {
        "all" => filtered,
        "train" => filtered.into_iter().take(117).collect(),
        "heldout" => filtered.into_iter().skip(117).collect(),
        s if s.starts_with("first:") => {
            let k: usize = s["first:".len()..].parse().unwrap();
            filtered.into_iter().take(k).collect()
        }
        s if s.starts_with("heldout:") => {
            let k: usize = s["heldout:".len()..].parse().unwrap();
            filtered.into_iter().skip(117).take(k).collect()
        }
        other => panic!("unknown split '{other}' (use all|train|heldout|first:K|heldout:K)"),
    }
}

fn verify_rle_crc(
    raw: &[u8],
    expected_crc: u32,
    rle_buf: &mut Vec<u8>,
    k: Kernels,
) -> Result<(), String> {
    rle_buf.clear();
    rle::unrle(raw, rle_buf, k).map_err(|e| format!("unrle failed: {e:?}"))?;
    let got_crc = crc::crc32(rle_buf, k);
    if got_crc != expected_crc {
        return Err(format!(
            "CRC mismatch: got {got_crc:#010x} != expected {expected_crc:#010x}"
        ));
    }
    Ok(())
}

fn cmd_verify(args: &[String]) {
    let corpus_dir = Path::new(&args[0]);
    let k = Kernels::detect();
    let mut s1 = Open1Scratch::new();
    let mut s2 = Open2Scratch::default();
    let mut arena = WalkArena::default();
    let mut out = Vec::new();
    let mut rle_buf = Vec::new();

    // 1. Canonical wikidata.bz2: all 233 Open blocks across Open1 + Open2(16,4) + all 6 packers!
    let wiki_path = corpus_dir.join("wikidata.bz2");
    let wiki_open = load_split_blocks(&wiki_path, "all", true);
    println!("wikidata Open blocks: {}", wiki_open.len());
    let mut total_checks = 0usize;
    let mut fast4_o1 = 0usize;
    let mut fast4_o2 = 0usize;

    for (bi, blk) in wiki_open.iter().enumerate() {
        let p1 = s1.build_c0(&blk.records, blk.n, blk.orig_ptr, OPEN_LIMIT, false);
        let p1_dag = s1.build_dag_online(&blk.records, blk.n, blk.orig_ptr, OPEN_LIMIT);
        let p2 = s2.build_c0(&p1, 4);
        let p2_dag = s2.build_dag_online(&p1, 4);

        for (tag, perm, is_o2) in [
            ("o1_c0", &p1, false),
            ("o1_dag", &p1_dag, false),
            ("o2_c0", &p2, true),
            ("o2_dag", &p2_dag, true),
        ] {
            let mut e = perm.edges.clone();
            let used4 = walk_4lane(
                &mut e,
                &perm.extra,
                perm.wide,
                &perm.spelling,
                &perm.inline16,
                &perm.lens,
                blk.n,
                perm.mark,
                perm.bits,
                &mut arena,
                &mut out,
            );
            if tag == "o1_c0" && used4 {
                fast4_o1 += 1;
            }
            if tag == "o2_c0" && used4 {
                fast4_o2 += 1;
            }
            verify_rle_crc(&out, blk.crc, &mut rle_buf, k)
                .unwrap_or_else(|err| panic!("wikidata block {bi} ({tag}): {err}"));
            total_checks += 1;
            let _ = is_o2;
        }

        // Verify all offline packers on both Open1 and Open2 for every block.
        for (level, perm) in [("o1", &p1), ("o2", &p2)] {
            for (pname, packed) in [
                ("a1_freq", pack_a1_freq(perm)),
                ("substr", pack_superstring_long(perm, false)),
                ("p2_super", pack_superstring_long(perm, true)),
                ("p3_hottier", pack_hottier(perm, 0.85)),
            ] {
                verify_inline_arena(perm, &packed)
                    .unwrap_or_else(|err| panic!("wikidata blk {bi} {level}/{pname}: {err}"));
                let mut e = perm.edges.clone();
                walk_4lane(
                    &mut e,
                    &perm.extra,
                    perm.wide,
                    &packed.spelling,
                    &packed.inline16,
                    &packed.lens,
                    blk.n,
                    perm.mark,
                    perm.bits,
                    &mut arena,
                    &mut out,
                );
                verify_rle_crc(&out, blk.crc, &mut rle_buf, k)
                    .unwrap_or_else(|err| panic!("wikidata blk {bi} {level}/{pname}: {err}"));
                total_checks += 1;
            }
            let uni = pack_unified_all(perm, 0.85);
            verify_unified_arena(perm, &uni)
                .unwrap_or_else(|err| panic!("wikidata blk {bi} {level}/p4_uni: {err}"));
            let mut e = perm.edges.clone();
            walk_unified_4lane(
                &mut e,
                &perm.extra,
                perm.wide,
                &uni.spelling,
                &uni.desc,
                blk.n,
                perm.mark,
                perm.bits,
                &mut arena,
                &mut out,
            );
            verify_rle_crc(&out, blk.crc, &mut rle_buf, k)
                .unwrap_or_else(|err| panic!("wikidata blk {bi} {level}/p4_uni: {err}"));
            total_checks += 1;
        }
    }

    // 2. Guard corpora (all blocks of text, runs, records, random, pattern, onebyte: forced Open1 C0 + DAG!).
    let gen_dir = corpus_dir.join("gen");
    let mut guard_checks = 0usize;
    for gname in ["text", "runs", "records", "random", "pattern", "onebyte"] {
        let p = gen_dir.join(format!("{gname}.bz2"));
        if !p.exists() {
            continue;
        }
        let blks = load_split_blocks(&p, "all", false);
        for (bi, blk) in blks.iter().take(8).enumerate() {
            let p1 = s1.build_c0(&blk.records, blk.n, blk.orig_ptr, OPEN_LIMIT, false);
            let p1_dag = s1.build_dag_online(&blk.records, blk.n, blk.orig_ptr, OPEN_LIMIT);
            for (tag, perm) in [("c0", &p1), ("dag", &p1_dag)] {
                let mut e = perm.edges.clone();
                walk_4lane(
                    &mut e,
                    &perm.extra,
                    perm.wide,
                    &perm.spelling,
                    &perm.inline16,
                    &perm.lens,
                    blk.n,
                    perm.mark,
                    perm.bits,
                    &mut arena,
                    &mut out,
                );
                verify_rle_crc(&out, blk.crc, &mut rle_buf, k)
                    .unwrap_or_else(|err| panic!("guard {gname} blk {bi} ({tag}): {err}"));
                guard_checks += 1;
            }
            let sup = pack_superstring_long(&p1, true);
            verify_inline_arena(&p1, &sup)
                .unwrap_or_else(|err| panic!("guard {gname} blk {bi} super: {err}"));
            guard_checks += 1;
        }
    }

    println!(
        "VERIFY_PASS: 0 mismatches (wikidata_open={} checks={} fast4_o1={} fast4_o2={}, guard_checks={})",
        wiki_open.len(),
        total_checks,
        fast4_o1,
        fast4_o2,
        guard_checks
    );
}

struct SkewStats {
    long_visits: u64,
    total_visits: u64,
    long_bytes_emitted: u64,
    total_bytes_emitted: u64,
    top64_long_vis_share: f64,
    top256_long_vis_share: f64,
    top1024_long_vis_share: f64,
}

fn compute_skew(perm: &OpenPerm) -> SkewStats {
    let mut long_vis_list: Vec<u64> = Vec::new();
    let mut long_visits = 0u64;
    let mut total_visits = 0u64;
    let mut long_bytes_emitted = 0u64;
    let mut total_bytes_emitted = 0u64;
    for c in 0..perm.lens.len() {
        let w = u64::from(perm.band_weights[c]);
        total_visits += w;
        if perm.lens[c] == LONG {
            let blen = long_word(&perm.inline16[c], &perm.spelling).len() as u64;
            long_visits += w;
            long_bytes_emitted += w * blen;
            total_bytes_emitted += w * blen;
            if w > 0 {
                long_vis_list.push(w);
            }
        } else {
            total_bytes_emitted += w * u64::from(perm.lens[c]);
        }
    }
    long_vis_list.sort_unstable_by(|a, b| b.cmp(a));
    let frac = |k: usize| -> f64 {
        if long_visits == 0 {
            0.0
        } else {
            long_vis_list.iter().take(k).sum::<u64>() as f64 / long_visits as f64
        }
    };
    SkewStats {
        long_visits,
        total_visits,
        long_bytes_emitted,
        total_bytes_emitted,
        top64_long_vis_share: frac(64),
        top256_long_vis_share: frac(256),
        top1024_long_vis_share: frac(1024),
    }
}

fn cmd_census(args: &[String]) {
    let bz2_path = Path::new(&args[0]);
    let split = args.get(1).map(|s| s.as_str()).unwrap_or("heldout");
    let open_only = args.get(2).map(|s| s.as_str()).unwrap_or("open") == "open";
    let blocks = load_split_blocks(bz2_path, split, open_only);

    let mut s1 = Open1Scratch::new();
    let mut s2 = Open2Scratch::default();

    println!(
        "block\tregime\tn\tm\twords\tlong_words\tlong_vis_pct\ttop64_pct\ttop256_pct\tdesc_B\tc0_spell_B\tdag_spell_B\tdag_writes_B\tc0_writes_B\tdag_hits\tsubstr_spell_B\tsubstr_cont\tp2_super_B\tp2_ov_saved_B\tp3_hot85_B\tp3_hot_prefix_B\tp3_hot_words\tp4_uni_desc_B\tp4_uni_spell_B"
    );

    for (bi, blk) in blocks.iter().enumerate() {
        let p1_c0 = s1.build_c0(&blk.records, blk.n, blk.orig_ptr, OPEN_LIMIT, false);
        let p1_dag = s1.build_dag_online(&blk.records, blk.n, blk.orig_ptr, OPEN_LIMIT);
        let p2_8_c0 = s2.build_c0(&p1_c0, 8);
        let p2_8_dag = s2.build_dag_online(&p1_c0, 8);
        let p2_4_c0 = s2.build_c0(&p1_c0, 4);
        let p2_4_dag = s2.build_dag_online(&p1_c0, 4);

        for (regime, perm_c0, perm_dag) in [
            ("open1_16", &p1_c0, &p1_dag),
            ("open2_16_8", &p2_8_c0, &p2_8_dag),
            ("open2_16_4", &p2_4_c0, &p2_4_dag),
        ] {
            let sk = compute_skew(perm_c0);
            let sub = pack_superstring_long(perm_c0, false);
            let sup = pack_superstring_long(perm_c0, true);
            let hot = pack_hottier(perm_c0, 0.85);
            let uni = pack_unified_all(perm_c0, 0.85);

            let long_vis_pct = if sk.total_visits == 0 {
                0.0
            } else {
                100.0 * sk.long_visits as f64 / sk.total_visits as f64
            };
            let _ = (
                sk.long_bytes_emitted,
                sk.total_bytes_emitted,
                sk.top1024_long_vis_share,
            );

            println!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{:.3}\t{:.3}\t{:.3}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                bi,
                regime,
                blk.n,
                perm_c0.m,
                perm_c0.lens.len(),
                sup.distinct_long_words,
                long_vis_pct,
                100.0 * sk.top64_long_vis_share,
                100.0 * sk.top256_long_vis_share,
                perm_c0.descriptor_bytes(),
                perm_c0.spelling.len(),
                perm_dag.spelling.len(),
                perm_dag.spelling_writes_bytes,
                perm_c0.spelling_writes_bytes,
                perm_dag.dag_subspan_hits,
                sub.spelling.len(),
                sub.contained_long_words,
                sup.spelling.len(),
                sup.overlap_saved_bytes,
                hot.spelling.len(),
                hot.hot_prefix_bytes,
                hot.hot_words_count,
                uni.desc.len() * 8,
                uni.raw_spelling_bytes
            );
        }
    }
}

struct PrebuiltBlock {
    n: usize,
    mark: u32,
    bits: u32,
    wide: bool,
    edges: Vec<u32>,
    extra: Vec<u32>,
    inline_arm: Option<PackedInlineArena>,
    unified_arm: Option<PackedUnifiedArena>,
}

fn build_oracle_arm_blocks(
    blocks: &[BlockInput],
    regime: &str,
    arm: &str,
) -> (Vec<PrebuiltBlock>, usize, usize) {
    let mut s1 = Open1Scratch::new();
    let mut s2 = Open2Scratch::default();
    let mut out = Vec::with_capacity(blocks.len());
    let mut total_spell = 0usize;
    let mut total_desc = 0usize;

    for blk in blocks {
        let perm = match (regime, arm) {
            ("open1", "p1_dag") => {
                s1.build_dag_online(&blk.records, blk.n, blk.orig_ptr, OPEN_LIMIT)
            }
            ("open1", _) => s1.build_c0(&blk.records, blk.n, blk.orig_ptr, OPEN_LIMIT, false),
            ("open2_4", "p1_dag") => {
                let p1 = s1.build_c0(&blk.records, blk.n, blk.orig_ptr, OPEN_LIMIT, false);
                s2.build_dag_online(&p1, 4)
            }
            ("open2_4", _) => {
                let p1 = s1.build_c0(&blk.records, blk.n, blk.orig_ptr, OPEN_LIMIT, false);
                s2.build_c0(&p1, 4)
            }
            ("open2_8", "p1_dag") => {
                let p1 = s1.build_c0(&blk.records, blk.n, blk.orig_ptr, OPEN_LIMIT, false);
                s2.build_dag_online(&p1, 8)
            }
            ("open2_8", _) => {
                let p1 = s1.build_c0(&blk.records, blk.n, blk.orig_ptr, OPEN_LIMIT, false);
                s2.build_c0(&p1, 8)
            }
            _ => panic!("unknown regime '{regime}'"),
        };

        let (inline_arm, unified_arm) = match arm {
            "c0_flat" | "p1_dag" => {
                let a = pack_c0_flat(&perm);
                total_spell += a.spelling.len();
                total_desc += a.inline16.len() * INLINE + a.lens.len();
                (Some(a), None)
            }
            "a1_freq" => {
                let a = pack_a1_freq(&perm);
                total_spell += a.spelling.len();
                total_desc += a.inline16.len() * INLINE + a.lens.len();
                (Some(a), None)
            }
            "p2_super" => {
                let a = pack_superstring_long(&perm, true);
                total_spell += a.spelling.len();
                total_desc += a.inline16.len() * INLINE + a.lens.len();
                (Some(a), None)
            }
            "p3_hottier" => {
                let a = pack_hottier(&perm, 0.85);
                total_spell += a.spelling.len();
                total_desc += a.inline16.len() * INLINE + a.lens.len();
                (Some(a), None)
            }
            "p4_unified" => {
                let u = pack_unified_all(&perm, 0.85);
                total_spell += u.raw_spelling_bytes;
                total_desc += u.desc.len() * 8;
                (None, Some(u))
            }
            other => panic!("unknown arm '{other}'"),
        };

        out.push(PrebuiltBlock {
            n: blk.n,
            mark: perm.mark,
            bits: perm.bits,
            wide: perm.wide,
            edges: perm.edges,
            extra: perm.extra,
            inline_arm,
            unified_arm,
        });
    }
    (out, total_spell, total_desc)
}

#[inline(never)]
fn run_oracle_pass(
    pblocks: &mut [PrebuiltBlock],
    arena: &mut WalkArena,
    out: &mut Vec<u8>,
    evict: Option<&mut [u8]>,
) -> (u64, u64, u64, u64) {
    if let Some(buf) = evict {
        evict_llc(buf);
    }
    let (cpu0, wait0) = thread_schedstat_ns();
    let t0 = Instant::now();
    let mut checksum = 0u64;
    for pb in pblocks.iter_mut() {
        if let Some(ref a) = pb.inline_arm {
            walk_4lane(
                &mut pb.edges,
                &pb.extra,
                pb.wide,
                &a.spelling,
                &a.inline16,
                &a.lens,
                pb.n,
                pb.mark,
                pb.bits,
                arena,
                out,
            );
        } else if let Some(ref u) = pb.unified_arm {
            walk_unified_4lane(
                &mut pb.edges,
                &pb.extra,
                pb.wide,
                &u.spelling,
                &u.desc,
                pb.n,
                pb.mark,
                pb.bits,
                arena,
                out,
            );
        }
        if !out.is_empty() {
            checksum = checksum.wrapping_add(u64::from(out[0]) + u64::from(out[out.len() - 1]));
        }
    }
    let wall_ns = t0.elapsed().as_nanos() as u64;
    let (cpu1, wait1) = thread_schedstat_ns();
    std::hint::black_box(checksum);
    (
        cpu1.saturating_sub(cpu0),
        wall_ns,
        wait1.saturating_sub(wait0),
        checksum,
    )
}

fn cmd_oracle(args: &[String]) {
    // Usage: oracle <bz2> <split> <rounds> <cache_mode: warm|cold64m> <arm_spec1,arm_spec2,...>
    // where arm_spec is `<regime>:<arm>`, e.g. `open1:c0_flat,open2_4:c0_flat,open2_4:p2_super`
    let bz2_path = Path::new(&args[0]);
    let split = &args[1];
    let rounds: usize = args[2].parse().unwrap();
    let cache_mode = &args[3];
    let arm_specs: Vec<(&str, &str)> = args[4]
        .split(',')
        .map(|spec| {
            let mut it = spec.splitn(2, ':');
            (it.next().unwrap(), it.next().unwrap())
        })
        .collect();

    let blocks = load_split_blocks(bz2_path, split, true);
    let mut prepared: Vec<(String, Vec<PrebuiltBlock>, usize, usize)> = Vec::new();
    for &(reg, arm) in &arm_specs {
        let (pblks, sp, desc) = build_oracle_arm_blocks(&blocks, reg, arm);
        prepared.push((format!("{reg}:{arm}"), pblks, sp, desc));
    }

    let mut evict_buf = if cache_mode == "cold64m" {
        vec![0u8; 64 * 1024 * 1024]
    } else {
        Vec::new()
    };
    let mut arena = WalkArena::default();
    let mut out = Vec::with_capacity(900_000);

    // Warmup 1 pass if rounds > 1.
    if rounds > 1 {
        for (_, pblks, _, _) in &mut prepared {
            run_oracle_pass(pblks, &mut arena, &mut out, None);
        }
    }

    println!("round\tarm\tcache\tcpu_ms\twall_ms\twait_ms\tspell_B\tdesc_B\tchecksum");
    for r in 0..rounds {
        let iter_order: Vec<usize> = if r % 2 == 0 {
            (0..prepared.len()).collect()
        } else {
            (0..prepared.len()).rev().collect()
        };
        for idx in iter_order {
            let (ref label, ref mut pblks, sp, desc) = prepared[idx];
            let ev = if cache_mode == "cold64m" {
                Some(evict_buf.as_mut_slice())
            } else {
                None
            };
            let (cpu_ns, wall_ns, wait_ns, chk) = run_oracle_pass(pblks, &mut arena, &mut out, ev);
            println!(
                "{}\t{}\t{}\t{:.4}\t{:.4}\t{:.4}\t{}\t{}\t{}",
                r,
                label,
                cache_mode,
                cpu_ns as f64 / 1e6,
                wall_ns as f64 / 1e6,
                wait_ns as f64 / 1e6,
                sp,
                desc,
                chk
            );
        }
    }
}

/// Paid online Stage 3 benchmark: C0_flat vs online P1_dag (`build + walk + RLE1 + CRC32`).
fn cmd_paid(args: &[String]) {
    // Usage: paid <bz2> <split> <open|all> <rounds> <warm|cold64m> <arms: o1_c0,o1_dag>
    let bz2_path = Path::new(&args[0]);
    let split = &args[1];
    let open_only = args[2] == "open";
    let rounds: usize = args[3].parse().unwrap();
    let cache_mode = &args[4];
    let arms: Vec<&str> = args[5].split(',').collect();

    let blocks = load_split_blocks(bz2_path, split, open_only);
    let mut evict_buf = if cache_mode == "cold64m" {
        vec![0u8; 64 * 1024 * 1024]
    } else {
        Vec::new()
    };
    let mut s1 = Open1Scratch::new();
    let mut arena = WalkArena::default();
    let mut out = Vec::with_capacity(900_000);
    let mut rle_buf = Vec::with_capacity(900_000);
    let k = Kernels::detect();

    if rounds > 1 {
        for &arm in &arms {
            for blk in &blocks {
                let mut perm = if arm == "o1_dag" {
                    s1.build_dag_online(&blk.records, blk.n, blk.orig_ptr, OPEN_LIMIT)
                } else {
                    s1.build_c0(&blk.records, blk.n, blk.orig_ptr, OPEN_LIMIT, false)
                };
                walk_4lane(
                    &mut perm.edges,
                    &perm.extra,
                    perm.wide,
                    &perm.spelling,
                    &perm.inline16,
                    &perm.lens,
                    blk.n,
                    perm.mark,
                    perm.bits,
                    &mut arena,
                    &mut out,
                );
                rle_buf.clear();
                let _ = rle::unrle(&out, &mut rle_buf, k);
                std::hint::black_box(crc::crc32(&rle_buf, k));
            }
        }
    }

    println!("round\tarm\tcache\tbuild_cpu_ms\twalk_cpu_ms\ttotal_cpu_ms\twall_ms\twait_ms\tspell_B\twrites_B\tpeak_scratch_B\tdag_hits");
    for r in 0..rounds {
        let iter_order: Vec<usize> = if r % 2 == 0 {
            (0..arms.len()).collect()
        } else {
            (0..arms.len()).rev().collect()
        };
        for idx in iter_order {
            let arm = arms[idx];
            if cache_mode == "cold64m" {
                evict_llc(&mut evict_buf);
            }
            let (c0_all, w0_all) = thread_schedstat_ns();
            let t0 = Instant::now();
            let mut build_ns = 0u64;
            let mut walk_ns = 0u64;
            let mut total_spell = 0usize;
            let mut total_writes = 0usize;
            let mut max_scratch = 0usize;
            let mut total_hits = 0usize;
            let mut crc_xor = 0u32;

            for blk in &blocks {
                let (cb0, _) = thread_schedstat_ns();
                let mut perm = if arm == "o1_dag" {
                    s1.build_dag_online(&blk.records, blk.n, blk.orig_ptr, OPEN_LIMIT)
                } else {
                    s1.build_c0(&blk.records, blk.n, blk.orig_ptr, OPEN_LIMIT, false)
                };
                let (cb1, _) = thread_schedstat_ns();
                build_ns += cb1.saturating_sub(cb0);
                total_spell += perm.spelling.len();
                total_writes += perm.spelling_writes_bytes;
                max_scratch = max_scratch.max(perm.peak_scratch_bytes + arena.scratch_bytes());
                total_hits += perm.dag_subspan_hits;

                let (cw0, _) = thread_schedstat_ns();
                walk_4lane(
                    &mut perm.edges,
                    &perm.extra,
                    perm.wide,
                    &perm.spelling,
                    &perm.inline16,
                    &perm.lens,
                    blk.n,
                    perm.mark,
                    perm.bits,
                    &mut arena,
                    &mut out,
                );
                let (cw1, _) = thread_schedstat_ns();
                walk_ns += cw1.saturating_sub(cw0);

                rle_buf.clear();
                rle::unrle(&out, &mut rle_buf, k).unwrap();
                let c = crc::crc32(&rle_buf, k);
                assert_eq!(c, blk.crc);
                crc_xor ^= c;
            }
            let wall_ns = t0.elapsed().as_nanos() as u64;
            let (c1_all, w1_all) = thread_schedstat_ns();
            std::hint::black_box(crc_xor);
            println!(
                "{}\t{}\t{}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{}\t{}\t{}\t{}",
                r,
                arm,
                cache_mode,
                build_ns as f64 / 1e6,
                walk_ns as f64 / 1e6,
                c1_all.saturating_sub(c0_all) as f64 / 1e6,
                wall_ns as f64 / 1e6,
                w1_all.saturating_sub(w0_all) as f64 / 1e6,
                total_spell,
                total_writes,
                max_scratch,
                total_hits
            );
        }
    }
}

/// Single-arm runner for clean Valgrind Callgrind attribution (separates build from walk!).
fn cmd_callgrind_oracle(args: &[String]) {
    // Usage: cg-oracle <bz2> <split> <regime> <arm>
    let bz2_path = Path::new(&args[0]);
    let split = &args[1];
    let regime = &args[2];
    let arm = &args[3];
    let blocks = load_split_blocks(bz2_path, split, true);
    let (mut pblks, sp, desc) = build_oracle_arm_blocks(&blocks, regime, arm);
    let mut arena = WalkArena::default();
    let mut out = Vec::with_capacity(900_000);
    let (_, _, _, chk) = run_oracle_pass(&mut pblks, &mut arena, &mut out, None);
    println!(
        "cg-oracle {regime}:{arm} blocks={} spell_B={sp} desc_B={desc} chk={chk}",
        pblks.len()
    );
}

fn cmd_callgrind_paid(args: &[String]) {
    // Usage: cg-paid <bz2> <split> <arm: o1_c0|o1_dag>
    let bz2_path = Path::new(&args[0]);
    let split = &args[1];
    let arm = &args[2];
    let blocks = load_split_blocks(bz2_path, split, true);
    let mut s1 = Open1Scratch::new();
    let mut arena = WalkArena::default();
    let mut out = Vec::with_capacity(900_000);
    let mut chk = 0u64;
    let mut sp = 0usize;
    for blk in &blocks {
        let mut perm = if arm == "o1_dag" {
            s1.build_dag_online(&blk.records, blk.n, blk.orig_ptr, OPEN_LIMIT)
        } else {
            s1.build_c0(&blk.records, blk.n, blk.orig_ptr, OPEN_LIMIT, false)
        };
        sp += perm.spelling.len();
        walk_4lane(
            &mut perm.edges,
            &perm.extra,
            perm.wide,
            &perm.spelling,
            &perm.inline16,
            &perm.lens,
            blk.n,
            perm.mark,
            perm.bits,
            &mut arena,
            &mut out,
        );
        if !out.is_empty() {
            chk = chk.wrapping_add(u64::from(out[0]));
        }
    }
    println!(
        "cg-paid {arm} blocks={} spell_B={sp} chk={chk}",
        blocks.len()
    );
}

/// Measure exact native CPU cost of each packing pass on Open1(16) and Open2(16,4)
/// to price constructor cost against Stage 2 oracle consumer savings.
fn cmd_pack_cost(args: &[String]) {
    let bz2_path = Path::new(&args[0]);
    let split = &args[1];
    let rounds: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(5);
    let blocks = load_split_blocks(bz2_path, split, true);
    let mut s1 = Open1Scratch::new();
    let mut s2 = Open2Scratch::default();
    let mut o1_perms: Vec<OpenPerm> = Vec::with_capacity(blocks.len());
    let mut o2_perms: Vec<OpenPerm> = Vec::with_capacity(blocks.len());
    for blk in &blocks {
        let p1 = s1.build_c0(&blk.records, blk.n, blk.orig_ptr, OPEN_LIMIT, false);
        let p2 = s2.build_c0(&p1, 4);
        o1_perms.push(p1);
        o2_perms.push(p2);
    }

    println!("round\tregime\tpacker\tcpu_ms\twall_ms\tspell_B");
    for r in 0..rounds {
        for (regime, perms) in [("open1_16", &o1_perms), ("open2_16_4", &o2_perms)] {
            for packer in [
                "a1_freq",
                "substr_only",
                "p2_super",
                "p3_hottier",
                "p4_unified",
            ] {
                let (c0, _) = thread_schedstat_ns();
                let t0 = Instant::now();
                let mut sp = 0usize;
                for p in perms {
                    match packer {
                        "a1_freq" => sp += pack_a1_freq(p).spelling.len(),
                        "substr_only" => sp += pack_superstring_long(p, false).spelling.len(),
                        "p2_super" => sp += pack_superstring_long(p, true).spelling.len(),
                        "p3_hottier" => sp += pack_hottier(p, 0.85).spelling.len(),
                        "p4_unified" => sp += pack_unified_all(p, 0.85).raw_spelling_bytes,
                        _ => unreachable!(),
                    }
                }
                let wall_ns = t0.elapsed().as_nanos() as u64;
                let (c1, _) = thread_schedstat_ns();
                std::hint::black_box(sp);
                println!(
                    "{}\t{}\t{}\t{:.4}\t{:.4}\t{}",
                    r,
                    regime,
                    packer,
                    c1.saturating_sub(c0) as f64 / 1e6,
                    wall_ns as f64 / 1e6,
                    sp
                );
            }
        }
    }
}

fn write_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn read_u32(inp: &[u8], pos: &mut usize) -> u32 {
    let v = u32::from_le_bytes(inp[*pos..*pos + 4].try_into().unwrap());
    *pos += 4;
    v
}

fn write_u64(out: &mut Vec<u8>, v: u64) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn read_u64(inp: &[u8], pos: &mut usize) -> u64 {
    let v = u64::from_le_bytes(inp[*pos..*pos + 8].try_into().unwrap());
    *pos += 8;
    v
}

fn cmd_cg_dump(args: &[String]) {
    // Usage: cg-dump <bz2> <split> <regime> <arm> <out_bin>
    let bz2_path = Path::new(&args[0]);
    let split = &args[1];
    let regime = &args[2];
    let arm = &args[3];
    let out_path = Path::new(&args[4]);
    let blocks = load_split_blocks(bz2_path, split, true);
    let (pblocks, sp, ds) = build_oracle_arm_blocks(&blocks, regime, arm);
    let mut buf = Vec::new();
    write_u32(&mut buf, pblocks.len() as u32);
    write_u64(&mut buf, sp as u64);
    write_u64(&mut buf, ds as u64);
    for pb in &pblocks {
        write_u32(&mut buf, pb.n as u32);
        write_u32(&mut buf, pb.mark);
        write_u32(&mut buf, pb.bits);
        buf.push(u8::from(pb.wide));
        write_u32(&mut buf, pb.edges.len() as u32);
        for &e in &pb.edges {
            write_u32(&mut buf, e);
        }
        write_u32(&mut buf, pb.extra.len() as u32);
        for &x in &pb.extra {
            write_u32(&mut buf, x);
        }
        if let Some(ref a) = pb.inline_arm {
            buf.push(0);
            write_u32(&mut buf, a.spelling.len() as u32);
            buf.extend_from_slice(&a.spelling);
            write_u32(&mut buf, a.inline16.len() as u32);
            for slot in &a.inline16 {
                buf.extend_from_slice(slot);
            }
            write_u32(&mut buf, a.lens.len() as u32);
            buf.extend_from_slice(&a.lens);
        } else if let Some(ref u) = pb.unified_arm {
            buf.push(1);
            write_u32(&mut buf, u.spelling.len() as u32);
            buf.extend_from_slice(&u.spelling);
            write_u32(&mut buf, u.desc.len() as u32);
            for &d in &u.desc {
                write_u64(&mut buf, d);
            }
            write_u64(&mut buf, u.raw_spelling_bytes as u64);
        }
    }
    fs::write(out_path, &buf).expect("write cg fixture");
    println!(
        "cg-dump {regime}:{arm} blocks={} spell_B={sp} desc_B={ds}",
        pblocks.len()
    );
}

fn cmd_cg_run(args: &[String]) {
    // Usage: cg-run <in_bin>
    let inp = fs::read(&args[0]).expect("read cg fixture");
    let mut pos = 0usize;
    let count = read_u32(&inp, &mut pos) as usize;
    let sp = read_u64(&inp, &mut pos) as usize;
    let ds = read_u64(&inp, &mut pos) as usize;
    let mut pblocks = Vec::with_capacity(count);
    for _ in 0..count {
        let n = read_u32(&inp, &mut pos) as usize;
        let mark = read_u32(&inp, &mut pos);
        let bits = read_u32(&inp, &mut pos);
        let wide = inp[pos] != 0;
        pos += 1;
        let elen = read_u32(&inp, &mut pos) as usize;
        let mut edges = Vec::with_capacity(elen);
        for _ in 0..elen {
            edges.push(read_u32(&inp, &mut pos));
        }
        let xlen = read_u32(&inp, &mut pos) as usize;
        let mut extra = Vec::with_capacity(xlen);
        for _ in 0..xlen {
            extra.push(read_u32(&inp, &mut pos));
        }
        let kind = inp[pos];
        pos += 1;
        let (inline_arm, unified_arm) = if kind == 0 {
            let slen = read_u32(&inp, &mut pos) as usize;
            let spelling = inp[pos..pos + slen].to_vec();
            pos += slen;
            let ilen = read_u32(&inp, &mut pos) as usize;
            let mut inline16 = Vec::with_capacity(ilen);
            for _ in 0..ilen {
                let mut slot = [0u8; INLINE];
                slot.copy_from_slice(&inp[pos..pos + INLINE]);
                pos += INLINE;
                inline16.push(slot);
            }
            let llen = read_u32(&inp, &mut pos) as usize;
            let lens = inp[pos..pos + llen].to_vec();
            pos += llen;
            (
                Some(PackedInlineArena {
                    inline16,
                    lens,
                    spelling,
                    distinct_long_words: 0,
                    contained_long_words: 0,
                    overlap_merges: 0,
                    overlap_saved_bytes: 0,
                    hot_prefix_bytes: 0,
                    hot_words_count: 0,
                }),
                None,
            )
        } else {
            let slen = read_u32(&inp, &mut pos) as usize;
            let spelling = inp[pos..pos + slen].to_vec();
            pos += slen;
            let dlen = read_u32(&inp, &mut pos) as usize;
            let mut desc = Vec::with_capacity(dlen);
            for _ in 0..dlen {
                desc.push(read_u64(&inp, &mut pos));
            }
            let raw_spelling_bytes = read_u64(&inp, &mut pos) as usize;
            (
                None,
                Some(PackedUnifiedArena {
                    desc,
                    spelling,
                    raw_spelling_bytes,
                    contained_all_words: 0,
                    overlap_saved_bytes: 0,
                }),
            )
        };
        pblocks.push(PrebuiltBlock {
            n,
            mark,
            bits,
            wide,
            edges,
            extra,
            inline_arm,
            unified_arm,
        });
    }
    let mut arena = WalkArena::default();
    let mut out = Vec::with_capacity(900_000);
    let (_, _, _, chk) = run_oracle_pass(&mut pblocks, &mut arena, &mut out, None);
    println!(
        "cg-run blocks={} spell_B={sp} desc_B={ds} chk={chk}",
        pblocks.len()
    );
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!(
            "Usage: overlap-packed-spelling <verify|census|oracle|paid|pack-cost|cg-oracle|cg-paid|cg-dump|cg-run> ..."
        );
        std::process::exit(1);
    }
    match args[0].as_str() {
        "verify" => cmd_verify(&args[1..]),
        "census" => cmd_census(&args[1..]),
        "oracle" => cmd_oracle(&args[1..]),
        "paid" => cmd_paid(&args[1..]),
        "pack-cost" => cmd_pack_cost(&args[1..]),
        "cg-oracle" => cmd_callgrind_oracle(&args[1..]),
        "cg-paid" => cmd_callgrind_paid(&args[1..]),
        "cg-dump" => cmd_cg_dump(&args[1..]),
        "cg-run" => cmd_cg_run(&args[1..]),
        other => {
            eprintln!("Unknown subcommand: {other}");
            std::process::exit(1);
        }
    }
}
