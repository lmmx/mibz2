#![forbid(unsafe_code)]

mod kernel;

use kernel::{BigramStats, CellsHarness, RunStats};
use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, BLOCK_MAGIC};
use mibz2::bwt::{build, walk, TVector};
use mibz2::mtf;
use mibz2::{combine, decode_block, scan, Kernels, Scratch};
use std::fs;
use std::hint::black_box;
use std::io::Write;
use std::path::Path;
use std::time::Instant;

struct BlockData {
    idx: usize,
    n: usize,
    p: u32,
    recs: Vec<u16>,
    walked: Vec<u8>,
    budget: usize,
    eager_admitted: bool,
    lazy_admitted: bool,
}

fn make_records(ll: &[u8]) -> Vec<u16> {
    let mut recs = Vec::new();
    for &c in ll {
        if let Some(last) = recs.last_mut() {
            if *last >> 8 == c as u16 && (*last & 0xFF) < 127 {
                *last += 1;
                continue;
            }
        }
        recs.push((c as u16) << 8 | 1);
    }
    recs
}

fn load_blocks(data: &[u8], sample: &str, need_walked: bool) -> Vec<BlockData> {
    let k = Kernels::detect();
    let (mut ll, mut counts, mut tt) = (Vec::new(), [0u32; 256], TVector::new());
    let mut syms = Vec::new();
    let mut blocks = Vec::new();
    let mut probe = CellsHarness::default();
    let mut st = RunStats::default();
    for (idx, span) in scan(data).enumerate() {
        let span = span.expect("valid bzip2 span");
        let mut br = Bits::at(data, span.start_bit);
        let Item::Block(b) =
            read_item(&mut br, span.level, std::mem::take(&mut syms)).expect("valid bzip2 block")
        else {
            panic!("expected block at bit {}", span.start_bit);
        };
        mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
        let n = ll.len();
        let recs = make_records(&ll);
        let eager_gate = CellsHarness::eager_admits(&recs, n);
        let lazy_gate = CellsHarness::lazy_admits(&recs, n);
        let (want, budget, forced) = match sample {
            "eager" => (eager_gate, CellsHarness::eager_budget(n), false),
            "lazy" => (lazy_gate, CellsHarness::lazy_budget(n), true),
            "all" => (true, n, true),
            other => panic!("unknown sample {other}: expected eager|lazy|all"),
        };
        if want {
            let ok = probe
                .slots(n, &recs, b.orig_ptr, budget, forced)
                .and_then(|()| probe.induce::<0, false>(budget, &mut st))
                .is_ok();
            if ok {
                let walked = if need_walked {
                    build(&ll, &counts, &mut tt);
                    let mut w = Vec::with_capacity(n);
                    walk(&tt, b.orig_ptr, &mut w);
                    w
                } else {
                    Vec::new()
                };
                blocks.push(BlockData {
                    idx,
                    n,
                    p: b.orig_ptr,
                    recs,
                    walked,
                    budget,
                    eager_admitted: eager_gate,
                    lazy_admitted: lazy_gate,
                });
            }
        }
        syms = b.syms;
    }
    blocks
}

fn verify_arm_output(name: &str, block_idx: usize, out: &[u8], walked: &[u8]) {
    if out != walked {
        let pos = out
            .iter()
            .zip(walked.iter())
            .position(|(a, b)| a != b)
            .unwrap_or(out.len().min(walked.len()));
        panic!(
            "{name}: block {block_idx} mismatch at byte {pos} (len {} vs {})",
            out.len(),
            walked.len()
        );
    }
}

const ARM_NAMES: [&str; 6] = [
    "base",
    "intern_rules",
    "intern_full",
    "intern_prev1",
    "intern_bw_local",
    "bigram_greedy",
];

#[allow(clippy::too_many_arguments)]
fn run_single_block_arm<const STATS: bool>(
    arm: usize,
    n: usize,
    recs: &[u16],
    p: u32,
    budget: usize,
    forced: bool,
    kern: &mut CellsHarness,
    out: &mut Vec<u8>,
    st: &mut RunStats,
    bst: &mut BigramStats,
) -> (u64, u64, u64, u64) {
    let t0 = Instant::now();
    kern.slots(n, recs, p, budget, forced).unwrap();
    let t1 = Instant::now();
    let (w, l) = match arm {
        0 => {
            let (w, l, _) = kern.induce::<0, STATS>(budget, st).unwrap();
            (w, l)
        }
        1 => {
            let (w, l, _) = kern.induce::<1, STATS>(budget, st).unwrap();
            (w, l)
        }
        2 => {
            let (w, l, _) = kern.induce::<2, STATS>(budget, st).unwrap();
            (w, l)
        }
        3 => {
            let (w, l, _) = kern.induce::<3, STATS>(budget, st).unwrap();
            (w, l)
        }
        4 | 5 => {
            let (w, l, _) = kern.induce::<4, STATS>(budget, st).unwrap();
            (w, l)
        }
        _ => unreachable!(),
    };
    let t2 = Instant::now();
    let (scan_ns, copy_ns) = match arm {
        0 => kern.write_owned_base::<STATS>(w, l, n, out, st),
        1 => kern.write_owned_canon::<STATS>(w, l, n, out, st),
        2..=4 => kern.write_owned_canon_bitset::<STATS>(w, l, n, out, st),
        5 => kern.write_bigram_greedy::<STATS>(w, l, n, out, bst),
        _ => unreachable!(),
    };
    (
        (t1 - t0).as_nanos() as u64,
        (t2 - t1).as_nanos() as u64,
        scan_ns,
        copy_ns,
    )
}

fn cmd_exhaustive() {
    let mut kern = CellsHarness::default();
    let mut out = Vec::new();
    let mut tt = TVector::new();
    let mut walked = Vec::new();
    let mut checked = 0u64;
    let mut full_period_count = 0u64;

    // 1. All binary columns up to length 10, every primary index p in 0..n.
    for n in 1..=10usize {
        for mask in 0..(1u32 << n) {
            let ll: Vec<u8> = (0..n).map(|i| ((mask >> i) & 1) as u8).collect();
            let mut counts = [0u32; 256];
            for &c in &ll {
                counts[c as usize] += 1;
            }
            build(&ll, &counts, &mut tt);
            let recs = make_records(&ll);
            for p in 0..n as u32 {
                walked.clear();
                walk(&tt, p, &mut walked);
                for (arm, &name) in ARM_NAMES.iter().enumerate() {
                    let mut st = RunStats::default();
                    let mut bst = BigramStats::default();
                    out.clear();
                    out.resize(n, 0xA5 ^ arm as u8);
                    run_single_block_arm::<true>(
                        arm, n, &recs, p, n, true, &mut kern, &mut out, &mut st, &mut bst,
                    );
                    verify_arm_output(name, checked as usize, &out, &walked);
                    if arm == 0 && st.full_period {
                        full_period_count += 1;
                    }
                }
                checked += 1;
            }
        }
    }

    // 2. Seeded random columns (alphabet 2, 3, 4, 8, 16; lengths 32..512).
    let mut rng = 0xDEAD_BEEF_CAFE_BABEu64;
    let mut next_u64 = || -> u64 {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        rng
    };
    for case in 0..600usize {
        let sigma = [2u8, 3, 4, 8, 16][case % 5];
        let n = 32 + (next_u64() as usize % 480);
        let mut ll = Vec::with_capacity(n);
        while ll.len() < n {
            let c = (next_u64() as u8) % sigma;
            let run = 1 + (next_u64() as usize % 12);
            for _ in 0..run.min(n - ll.len()) {
                ll.push(c);
            }
        }
        let mut counts = [0u32; 256];
        for &c in &ll {
            counts[c as usize] += 1;
        }
        build(&ll, &counts, &mut tt);
        let recs = make_records(&ll);
        let p = (next_u64() as u32) % (n as u32);
        walked.clear();
        walk(&tt, p, &mut walked);

        for (arm, &name) in ARM_NAMES.iter().enumerate() {
            let mut st = RunStats::default();
            let mut bst = BigramStats::default();
            out.clear();
            out.resize(n, 0x5A ^ arm as u8);
            run_single_block_arm::<true>(
                arm, n, &recs, p, n, true, &mut kern, &mut out, &mut st, &mut bst,
            );
            verify_arm_output(name, case, &out, &walked);
        }
        checked += 1;
    }

    println!(
        "{{\"cmd\":\"exhaustive\",\"arms\":{},\"checked\":{checked},\"full_period_binary\":{full_period_count},\"failures\":0}}",
        ARM_NAMES.len()
    );
}

fn cmd_audit(file: &str, sample: &str) {
    let data = fs::read(file).expect("read corpus file");
    let blocks = load_blocks(&data, sample, true);
    drop(data);
    assert!(!blocks.is_empty(), "no admitted blocks");

    let mut kern = CellsHarness::default();
    let mut out = Vec::new();
    let mut tot = [RunStats::default(); 5];
    let mut tot_bg = BigramStats::default();
    let mut tot_orig = kernel::OriginStats::default();
    let mut total_bytes = 0u64;
    let mut total_recs = 0u64;
    let mut lyndon_exact_blocks = 0u64;
    let mut lyndon_gap_total = 0u64;
    let mut full_blocks = 0u64;

    let add_stats = |dst: &mut RunStats, src: &RunStats| {
        dst.cells += src.cells;
        dst.small_joins += src.small_joins;
        dst.rule_joins_unmarked += src.rule_joins_unmarked;
        dst.rule_joins_marked += src.rule_joins_marked;
        dst.rules_stored += src.rules_stored;
        dst.arena_bytes += src.arena_bytes;
        dst.arena_probes += src.arena_probes;
        dst.arena_hits += src.arena_hits;
        dst.rule_probes += src.rule_probes;
        dst.rule_hits += src.rule_hits;
        dst.reg_hits += src.reg_hits;
        dst.live_rules += src.live_rules;
        dst.arena_writes += src.arena_writes;
        dst.arena_write_bytes += src.arena_write_bytes;
        dst.commands += src.commands;
        dst.copy_bytes += src.copy_bytes;
    };

    let forced = sample != "eager";
    for b in &blocks {
        total_bytes += b.n as u64;
        total_recs += b.recs.len() as u64;

        for arm in 0..5usize {
            let mut st = RunStats::default();
            let mut bst = BigramStats::default();
            out.clear();
            out.resize(b.n, 0xA5 ^ arm as u8);
            run_single_block_arm::<true>(
                arm, b.n, &b.recs, b.p, b.budget, forced, &mut kern, &mut out, &mut st, &mut bst,
            );
            verify_arm_output(ARM_NAMES[arm], b.idx, &out, &b.walked);
            add_stats(&mut tot[arm], &st);
            if arm == 0 && st.full_period {
                full_blocks += 1;
            }
        }

        // Bigram greedy on intern_bw_local
        let mut st = RunStats::default();
        let mut bg = BigramStats::default();
        out.clear();
        out.resize(b.n, 0x3C);
        run_single_block_arm::<true>(
            5, b.n, &b.recs, b.p, b.budget, forced, &mut kern, &mut out, &mut st, &mut bg,
        );
        verify_arm_output("bigram_greedy", b.idx, &out, &b.walked);
        tot_bg.tokens += bg.tokens;
        tot_bg.first_occ_copies += bg.first_occ_copies;
        tot_bg.coalesced_events += bg.coalesced_events;
        tot_bg.greedy_events += bg.greedy_events;
        tot_bg.greedy_probes += bg.greedy_probes;
        tot_bg.greedy_hits += bg.greedy_hits;
        tot_bg.greedy_copy_bytes += bg.greedy_copy_bytes;

        // Structural origin & Lyndon check
        kern.slots(b.n, &b.recs, b.p, b.budget, forced).unwrap();
        let (_wo, _lo, orig) = kern.audit_origin(b.budget).unwrap();
        if orig.unique_canonical_rules == orig.distinct_spelled_strings {
            lyndon_exact_blocks += 1;
        } else {
            lyndon_gap_total += orig
                .unique_canonical_rules
                .saturating_sub(orig.distinct_spelled_strings);
        }
        tot_orig.total_rule_joins_unmarked += orig.total_rule_joins_unmarked;
        tot_orig.unique_canonical_rules += orig.unique_canonical_rules;
        tot_orig.duplicate_rule_joins += orig.duplicate_rule_joins;
        tot_orig.distinct_spelled_strings += orig.distinct_spelled_strings;
        tot_orig.dup_left_was_hit += orig.dup_left_was_hit;
        tot_orig.dup_right_was_hit += orig.dup_right_was_hit;
        tot_orig.dup_both_were_hits += orig.dup_both_were_hits;
        tot_orig.dup_neither_was_hit += orig.dup_neither_was_hit;
        tot_orig.dup_dist_le_4 += orig.dup_dist_le_4;
        tot_orig.dup_dist_le_64 += orig.dup_dist_le_64;
        tot_orig.dup_dist_le_1024 += orig.dup_dist_le_1024;
        tot_orig.dup_dist_gt_1024 += orig.dup_dist_gt_1024;
        tot_orig.dup_same_aw_as_prev_step += orig.dup_same_aw_as_prev_step;
        tot_orig.dup_same_bw_as_prev_step += orig.dup_same_bw_as_prev_step;
    }

    println!(
        "{{\"cmd\":\"audit\",\"sample\":{sample:?},\"blocks\":{},\"full_period\":{full_blocks},\"rows\":{total_bytes},\"records\":{total_recs},\"exact_failures\":0}}",
        blocks.len()
    );
    for (i, name) in ARM_NAMES[..5].iter().enumerate() {
        let s = &tot[i];
        println!(
            "{{\"arm\":{name:?},\"cells\":{},\"small_joins\":{},\"rule_joins_unmarked\":{},\"rule_joins_marked\":{},\"rules_stored\":{},\"arena_bytes\":{},\"reg_hits\":{},\"arena_probes\":{},\"arena_hits\":{},\"rule_probes\":{},\"rule_hits\":{},\"live_rules\":{},\"arena_writes\":{},\"arena_write_bytes\":{},\"commands\":{},\"copy_bytes\":{},\"total_dispatches\":{}}}",
            s.cells,
            s.small_joins,
            s.rule_joins_unmarked,
            s.rule_joins_marked,
            s.rules_stored,
            s.arena_bytes,
            s.reg_hits,
            s.arena_probes,
            s.arena_hits,
            s.rule_probes,
            s.rule_hits,
            s.live_rules,
            s.arena_writes,
            s.arena_write_bytes,
            s.commands,
            s.copy_bytes,
            s.arena_writes + s.commands,
        );
    }
    println!(
        "{{\"arm\":\"bigram_greedy\",\"tokens\":{},\"first_occ_copies\":{},\"coalesced_events\":{},\"greedy_events\":{},\"greedy_probes\":{},\"greedy_hits\":{},\"greedy_copy_bytes\":{}}}",
        tot_bg.tokens,
        tot_bg.first_occ_copies,
        tot_bg.coalesced_events,
        tot_bg.greedy_events,
        tot_bg.greedy_probes,
        tot_bg.greedy_hits,
        tot_bg.greedy_copy_bytes,
    );
    println!(
        "{{\"origin_audit\":true,\"blocks\":{},\"lyndon_exact_blocks\":{lyndon_exact_blocks},\"lyndon_gap_total\":{lyndon_gap_total},\"total_rule_joins_unmarked\":{},\"unique_canonical_rules\":{},\"distinct_spelled_strings\":{},\"duplicate_rule_joins\":{},\"dup_left_was_hit\":{},\"dup_right_was_hit\":{},\"dup_both_were_hits\":{},\"dup_neither_was_hit\":{},\"dup_dist_le_4\":{},\"dup_dist_le_64\":{},\"dup_dist_le_1024\":{},\"dup_dist_gt_1024\":{},\"dup_same_aw_as_prev_step\":{},\"dup_same_bw_as_prev_step\":{}}}",
        blocks.len(),
        tot_orig.total_rule_joins_unmarked,
        tot_orig.unique_canonical_rules,
        tot_orig.distinct_spelled_strings,
        tot_orig.duplicate_rule_joins,
        tot_orig.dup_left_was_hit,
        tot_orig.dup_right_was_hit,
        tot_orig.dup_both_were_hits,
        tot_orig.dup_neither_was_hit,
        tot_orig.dup_dist_le_4,
        tot_orig.dup_dist_le_64,
        tot_orig.dup_dist_le_1024,
        tot_orig.dup_dist_gt_1024,
        tot_orig.dup_same_aw_as_prev_step,
        tot_orig.dup_same_bw_as_prev_step,
    );
}

#[derive(Clone, Copy, Default)]
struct ArmTimes {
    slots_ns: u64,
    induce_ns: u64,
    scan_ns: u64,
    copy_ns: u64,
    fold: u64,
}

fn run_arm_once(
    arm: usize,
    blocks: &[BlockData],
    forced: bool,
    kern: &mut CellsHarness,
    out: &mut Vec<u8>,
    per_block: Option<&mut Vec<[u64; 4]>>,
) -> ArmTimes {
    let mut t = ArmTimes::default();
    let mut st = RunStats::default();
    let mut bst = BigramStats::default();
    let mut pb = per_block;
    for (bi, b) in blocks.iter().enumerate() {
        let (s_ns, i_ns, sc_ns, cp_ns) = run_single_block_arm::<false>(
            arm, b.n, &b.recs, b.p, b.budget, forced, kern, out, &mut st, &mut bst,
        );
        t.slots_ns += s_ns;
        t.induce_ns += i_ns;
        t.scan_ns += sc_ns;
        t.copy_ns += cp_ns;
        let sample_byte = black_box(out[0]) as u64 ^ (black_box(out[b.n - 1]) as u64) << 8;
        t.fold = t.fold.wrapping_mul(31).wrapping_add(sample_byte);
        if let Some(ref mut v) = pb {
            v[bi][0] = v[bi][0].min(s_ns);
            v[bi][1] = v[bi][1].min(i_ns);
            v[bi][2] = v[bi][2].min(sc_ns);
            v[bi][3] = v[bi][3].min(cp_ns);
        }
    }
    t
}

fn parse_arms(spec: Option<&str>) -> Vec<usize> {
    match spec {
        None => (0..ARM_NAMES.len()).collect(),
        Some(s) => s
            .split(',')
            .map(|name| {
                ARM_NAMES
                    .iter()
                    .position(|&a| a == name)
                    .unwrap_or_else(|| panic!("unknown arm {name}"))
            })
            .collect(),
    }
}

fn cmd_bench(
    file: &str,
    sample: &str,
    reps: usize,
    warmups: usize,
    arms: &[usize],
    per_block_path: Option<&str>,
) {
    let data = fs::read(file).expect("read corpus file");
    let mut blocks = load_blocks(&data, sample, true);
    drop(data);
    assert!(!blocks.is_empty(), "no admitted blocks");
    let forced = sample != "eager";

    let mut kern = CellsHarness::default();
    let mut out = Vec::new();
    for b in &blocks {
        for &arm in arms {
            let mut st = RunStats::default();
            let mut bst = BigramStats::default();
            out.clear();
            out.resize(b.n, 0xA5 ^ arm as u8);
            run_single_block_arm::<false>(
                arm, b.n, &b.recs, b.p, b.budget, forced, &mut kern, &mut out, &mut st, &mut bst,
            );
            verify_arm_output(ARM_NAMES[arm], b.idx, &out, &b.walked);
        }
    }
    for b in &mut blocks {
        b.walked = Vec::new();
        b.walked.shrink_to_fit();
    }

    let n_arms = arms.len();
    let mut pb_mins = if per_block_path.is_some() {
        vec![vec![[u64::MAX; 4]; blocks.len()]; n_arms]
    } else {
        Vec::new()
    };
    let rows_sum: u64 = blocks.iter().map(|b| b.n as u64).sum();

    for round in 0..(warmups + reps) {
        let mut order: Vec<usize> = (0..n_arms).map(|k| (k + round) % n_arms).collect();
        if round % 2 == 1 {
            order.reverse();
        }
        let is_warmup = round < warmups;
        let measured_idx = round.saturating_sub(warmups);
        for (pos, &slot) in order.iter().enumerate() {
            let arm = arms[slot];
            let pb_arg = if !is_warmup && !pb_mins.is_empty() {
                Some(&mut pb_mins[slot])
            } else {
                None
            };
            let t = run_arm_once(arm, &blocks, forced, &mut kern, &mut out, pb_arg);
            if !is_warmup {
                let write_ns = t.scan_ns + t.copy_ns;
                let total_ns = t.slots_ns + t.induce_ns + write_ns;
                println!(
                    "{{\"round\":{measured_idx},\"position\":{pos},\"sample\":{sample:?},\"arm\":{:?},\"blocks\":{},\"rows\":{rows_sum},\"slots_ns\":{},\"induce_ns\":{},\"scan_ns\":{},\"copy_ns\":{},\"write_ns\":{write_ns},\"total_ns\":{total_ns},\"fold\":{}}}",
                    ARM_NAMES[arm],
                    blocks.len(),
                    t.slots_ns,
                    t.induce_ns,
                    t.scan_ns,
                    t.copy_ns,
                    t.fold,
                );
            }
        }
    }

    if let Some(path) = per_block_path {
        let mut f = fs::File::create(path).expect("create per-block file");
        for (bi, b) in blocks.iter().enumerate() {
            write!(
                f,
                "{{\"block\":{},\"rows\":{},\"records\":{},\"eager\":{},\"lazy\":{}",
                b.idx,
                b.n,
                b.recs.len(),
                b.eager_admitted,
                b.lazy_admitted
            )
            .unwrap();
            for (slot, &arm) in arms.iter().enumerate() {
                let a = ARM_NAMES[arm];
                write!(
                    f,
                    ",\"{a}_induce_ns\":{},\"{a}_scan_ns\":{},\"{a}_copy_ns\":{}",
                    pb_mins[slot][bi][1], pb_mins[slot][bi][2], pb_mins[slot][bi][3]
                )
                .unwrap();
            }
            writeln!(f, "}}").unwrap();
        }
    }
}

#[derive(Default)]
struct BitWriter {
    bytes: Vec<u8>,
    acc: u64,
    bits: u32,
}

impl BitWriter {
    fn put(&mut self, v: u64, n: u32) {
        self.acc = (self.acc << n) | (v & ((1u64 << n).wrapping_sub(1)));
        self.bits += n;
        while self.bits >= 8 {
            self.bits -= 8;
            self.bytes.push((self.acc >> self.bits) as u8);
        }
    }
    fn finish(mut self) -> Vec<u8> {
        if self.bits > 0 {
            self.bytes.push((self.acc << (8 - self.bits)) as u8);
        }
        self.bytes
    }
}

fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    let bits = (data.len() as u64) * 8;
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bits.to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes(chunk[4 * i..4 * i + 4].try_into().unwrap());
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (x, y) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *x = x.wrapping_add(y);
        }
    }
    h.iter().map(|v| format!("{v:08x}")).collect()
}

fn cmd_build_wikidata(windows_dir: &str, out_path: &str) {
    let mut combined = Vec::new();
    let mut total_blocks = 0usize;
    let mut total_decoded = 0usize;
    for wi in 0..12 {
        let p = Path::new(windows_dir).join(format!("w{wi:02}.bin"));
        let data = fs::read(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()));
        let mut bit = (0..data.len() as u64 * 8 - 48)
            .find(|&b| {
                let mut br = Bits::at(&data, b);
                (br.bits(24) as u64) << 24 | br.bits(24) as u64 == BLOCK_MAGIC
            })
            .expect("find first block magic");
        let mut level = 9u32;
        let mut blocks: Vec<(u64, u64, u32)> = Vec::new();
        let mut want = Vec::new();
        let mut scratch: Scratch = Scratch::default();
        let mut syms = Vec::new();
        loop {
            let mut br = Bits::at(&data, bit);
            let item = read_item(&mut br, level, syms);
            if br.overran() {
                break;
            }
            let end = br.bit_pos();
            match item {
                Ok(Item::Block(b)) => {
                    let crc = decode_block(&b, Kernels::detect(), &mut scratch, &mut want)
                        .expect("decode block");
                    blocks.push((bit, end, crc));
                    syms = b.syms;
                    bit = end;
                }
                Ok(Item::End(_)) => {
                    let at = end.div_ceil(8) as usize;
                    match data.get(at..at + 4) {
                        Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => {
                            level = (l - b'0') as u32;
                            bit = (at as u64 + 4) * 8;
                            syms = Vec::new();
                        }
                        _ => break,
                    }
                }
                Err((k, _)) => panic!("w{wi:02} at bit {bit}: {k}"),
            }
        }
        let mut w = BitWriter::default();
        for &c in b"BZh9" {
            w.put(c as u64, 8);
        }
        for &(s, e, _) in &blocks {
            let mut br = Bits::at(&data, s);
            let mut left = e - s;
            while left > 0 {
                let n = left.min(32) as u32;
                w.put(br.bits(n) as u64, n);
                left -= n as u64;
            }
        }
        w.put(0x1772_4538_5090, 48);
        w.put(combine(blocks.iter().map(|b| b.2)) as u64, 32);
        combined.extend_from_slice(&w.finish());
        total_blocks += blocks.len();
        total_decoded += want.len();
    }
    let got = sha256_hex(&combined);
    let want_sha = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915";
    assert_eq!(got, want_sha, "wikidata.bz2 SHA-256 mismatch");
    if let Some(parent) = Path::new(out_path).parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(out_path, &combined).expect("write wikidata.bz2");
    println!(
        "{{\"cmd\":\"build-wikidata\",\"blocks\":{total_blocks},\"decoded_bytes\":{total_decoded},\"stream_bytes\":{},\"sha256\":{got:?}}}",
        combined.len()
    );
}

fn cmd_run_arm(arm_name: &str, file: &str, sample: &str, reps: usize, stage: &str) {
    let arm = ARM_NAMES
        .iter()
        .position(|&a| a == arm_name)
        .unwrap_or_else(|| panic!("unknown arm {arm_name}"));
    let stage_id: u8 = match stage {
        "slots" => 0,
        "induce" => 1,
        "all" => 2,
        other => panic!("unknown stage {other}: expected slots|induce|all"),
    };
    let data = fs::read(file).expect("read corpus file");
    let blocks = load_blocks(&data, sample, false);
    drop(data);
    assert!(!blocks.is_empty(), "no admitted blocks");
    let forced = sample != "eager";

    let mut kern = CellsHarness::default();
    let max_n = blocks.iter().map(|b| b.n).max().unwrap_or(0);
    let mut out = Vec::with_capacity(max_n);

    let rows_sum: u64 = blocks.iter().map(|b| b.n as u64).sum();
    let recs_sum: u64 = blocks.iter().map(|b| b.recs.len() as u64).sum();
    let t_loop = Instant::now();
    let (mut slots_ns, mut induce_ns, mut scan_ns, mut copy_ns, mut fold) =
        (0u64, 0u64, 0u64, 0u64, 0u64);
    let mut st = RunStats::default();
    let mut bst = BigramStats::default();
    for _ in 0..reps {
        for b in &blocks {
            let t0 = Instant::now();
            kern.slots(b.n, &b.recs, b.p, b.budget, forced).unwrap();
            let t1 = Instant::now();
            slots_ns += (t1 - t0).as_nanos() as u64;
            if stage_id == 0 {
                fold = fold.wrapping_mul(31).wrapping_add(black_box(b.n as u64));
                continue;
            }
            let (w, l) = match arm {
                0 => {
                    let (w, l, _) = kern.induce::<0, false>(b.budget, &mut st).unwrap();
                    (w, l)
                }
                1 => {
                    let (w, l, _) = kern.induce::<1, false>(b.budget, &mut st).unwrap();
                    (w, l)
                }
                2 => {
                    let (w, l, _) = kern.induce::<2, false>(b.budget, &mut st).unwrap();
                    (w, l)
                }
                3 => {
                    let (w, l, _) = kern.induce::<3, false>(b.budget, &mut st).unwrap();
                    (w, l)
                }
                4 | 5 => {
                    let (w, l, _) = kern.induce::<4, false>(b.budget, &mut st).unwrap();
                    (w, l)
                }
                _ => unreachable!(),
            };
            let t2 = Instant::now();
            induce_ns += (t2 - t1).as_nanos() as u64;
            if stage_id == 1 {
                fold = fold
                    .wrapping_mul(31)
                    .wrapping_add(black_box(((w as u64) << 32) | l as u64));
                continue;
            }
            let (sc, cp) = match arm {
                0 => kern.write_owned_base::<false>(w, l, b.n, &mut out, &mut st),
                1 => kern.write_owned_canon::<false>(w, l, b.n, &mut out, &mut st),
                2..=4 => kern.write_owned_canon_bitset::<false>(w, l, b.n, &mut out, &mut st),
                5 => kern.write_bigram_greedy::<false>(w, l, b.n, &mut out, &mut bst),
                _ => unreachable!(),
            };
            scan_ns += sc;
            copy_ns += cp;
            let sb = (black_box(out[0]) as u64)
                | ((black_box(out[b.n / 3]) as u64) << 8)
                | ((black_box(out[(2 * b.n) / 3]) as u64) << 16)
                | ((black_box(out[b.n - 1]) as u64) << 24);
            fold = fold.wrapping_mul(31).wrapping_add(sb);
        }
    }
    let loop_s = t_loop.elapsed().as_secs_f64();
    let write_ns = scan_ns + copy_ns;
    println!(
        "{{\"cmd\":\"run-arm\",\"arm\":{arm_name:?},\"sample\":{sample:?},\"stage\":{stage:?},\"reps\":{reps},\"blocks\":{},\"rows\":{rows_sum},\"records\":{recs_sum},\"loop_s\":{loop_s:.6},\"slots_ns\":{slots_ns},\"induce_ns\":{induce_ns},\"scan_ns\":{scan_ns},\"copy_ns\":{copy_ns},\"write_ns\":{write_ns},\"fold\":{fold}}}",
        blocks.len(),
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!(
            "usage:\n  {} build-wikidata WINDOWS_DIR OUT_BZ2\n  {} exhaustive\n  {} audit FILE eager|lazy|all\n  {} run-arm ARM FILE eager|lazy|all REPS [slots|induce|all]\n  {} bench FILE eager|lazy|all REPS [WARMUPS] [--arms A,B,...] [--per-block PATH]",
            args[0], args[0], args[0], args[0], args[0]
        );
        std::process::exit(2);
    }
    match args[1].as_str() {
        "build-wikidata" => cmd_build_wikidata(&args[2], &args[3]),
        "exhaustive" => cmd_exhaustive(),
        "audit" => cmd_audit(&args[2], &args[3]),
        "run-arm" => {
            let arm = &args[2];
            let file = &args[3];
            let sample = &args[4];
            let reps: usize = args[5].parse().expect("REPS");
            let stage = args.get(6).map(|s| s.as_str()).unwrap_or("all");
            cmd_run_arm(arm, file, sample, reps, stage);
        }
        "bench" => {
            let file = &args[2];
            let sample = &args[3];
            let reps: usize = args[4].parse().expect("REPS");
            let mut warmups = 1usize;
            let mut arms_spec: Option<&str> = None;
            let mut per_block: Option<&str> = None;
            let mut i = 5usize;
            if i < args.len() && !args[i].starts_with("--") {
                warmups = args[i].parse().expect("WARMUPS");
                i += 1;
            }
            while i < args.len() {
                if args[i] == "--per-block" && i + 1 < args.len() {
                    per_block = Some(&args[i + 1]);
                    i += 2;
                } else if args[i] == "--arms" && i + 1 < args.len() {
                    arms_spec = Some(&args[i + 1]);
                    i += 2;
                } else {
                    panic!("unknown arg {}", args[i]);
                }
            }
            let arms = parse_arms(arms_spec);
            cmd_bench(file, sample, reps, warmups, &arms, per_block);
        }
        other => {
            eprintln!("unknown subcommand {other}");
            std::process::exit(2);
        }
    }
}
