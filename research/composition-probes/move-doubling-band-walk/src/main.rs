#![forbid(unsafe_code)]

use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, Symbols, BLOCK_MAGIC};
use mibz2::bwt::{InverseBwt, OpenCells, Segmented};
use mibz2::runs::{self, Runs};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{decode_block, Kernels, Scratch};
use move_doubling_band_walk::fast_walk::*;
use move_doubling_band_walk::move_table::*;
use move_doubling_band_walk::varmove::*;
use std::path::Path;
use std::time::Instant;

fn thread_cpu_ns() -> u64 {
    let s = std::fs::read_to_string("/proc/thread-self/schedstat")
        .expect("read /proc/thread-self/schedstat");
    s.split_whitespace()
        .next()
        .expect("schedstat field 0")
        .parse::<u64>()
        .expect("parse schedstat ns")
}

#[derive(Default)]
struct BitWriter {
    out: Vec<u8>,
    buf: u64,
    n: u32,
}

impl BitWriter {
    fn put(&mut self, v: u64, bits: u32) {
        self.buf = (self.buf << bits) | (v & ((1u64 << bits) - 1));
        self.n += bits;
        while self.n >= 8 {
            self.n -= 8;
            self.out.push((self.buf >> self.n) as u8);
        }
    }

    fn finish(mut self) -> Vec<u8> {
        if self.n > 0 {
            self.out.push((self.buf << (8 - self.n)) as u8);
        }
        self.out
    }
}

fn cmd_build_wikidata(win_dir: &Path, out_path: &Path) {
    let mut files: Vec<_> = std::fs::read_dir(win_dir)
        .expect("read win_dir")
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("bin"))
        .collect();
    files.sort();
    assert_eq!(files.len(), 12, "expected 12 wikidata windows w00..w11");

    let mut combined_out = Vec::new();
    let mut total_blocks = 0usize;
    let mut total_bytes = 0usize;
    let mut scratch: Scratch = Scratch::default();
    let k = Kernels::detect();

    for path in &files {
        let data = std::fs::read(path).expect("read window");
        let first = (0..data.len() as u64 * 8 - 48).find(|&b| {
            let mut br = Bits::at(&data, b);
            ((br.bits(24) as u64) << 24 | br.bits(24) as u64) == BLOCK_MAGIC
        });
        let Some(mut bit) = first else { continue };
        let mut level = 9u32;
        let mut blocks: Vec<(u64, u64, u32)> = Vec::new();
        let mut want = Vec::new();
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
                    let crc = decode_block(&b, k, &mut scratch, &mut want).expect("decode_block");
                    total_bytes += want.len();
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
                Err((err, _)) => panic!("{path:?}: bit {bit}: {err}"),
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
        w.put(mibz2::combine(blocks.iter().map(|b| b.2)) as u64, 32);
        let stream = w.finish();
        total_blocks += blocks.len();
        combined_out.extend_from_slice(&stream);
    }

    std::fs::write(out_path, &combined_out).expect("write wikidata.bz2");
    eprintln!(
        "Built {}: {} bytes, {} blocks, {} decoded bytes",
        out_path.display(),
        combined_out.len(),
        total_blocks,
        total_bytes
    );
}

struct LoadedBlock {
    n: usize,
    orig_ptr: u32,
    is_open: bool,
    takes_runs: bool,
    runs: Runs,
    ll: Vec<u8>,
    counts: [u32; 256],
    ref_bwt: Vec<u8>,
    ref_fnv: u64,
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

fn is_open_block(b: &Symbols, r: &Runs, n: usize, k: Kernels) -> bool {
    // Match production OpenCells eligibility: takes_runs && n >= 65536 (non-runt) && OpenCells::invert_runs succeeds.
    if !runs::takes_runs(b) || n < 65_536 {
        return false;
    }
    let mut open = OpenCells::default();
    let mut tmp = Vec::new();
    open.invert_runs(r, n, b.orig_ptr, &mut tmp, k)
}

fn load_corpus_blocks(path: &Path, k: Kernels) -> Vec<LoadedBlock> {
    let data = std::fs::read(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let mut scanner = Scanner::new(SliceSource(&data));
    let mut blocks = Vec::new();
    let mut seg = Segmented::default();
    let mut syms = Vec::new();

    while let Event::Block { symbols: b, .. } = scanner.next(syms).expect("scan") {
        let takes = runs::takes_runs(&b);
        let mut r = Runs::default();
        let mut ll = Vec::new();
        let mut counts = [0u32; 256];
        let n: usize;
        let mut ref_bwt = Vec::new();
        if takes {
            n = runs::front(&b, &mut r, k).expect("runs::front");
            let ok = seg.invert_runs(&r, n, b.orig_ptr, &mut ref_bwt, k);
            assert!(ok, "Segmented::invert_runs failed on takes_runs block");
        } else {
            n = mibz2::mtf::mtf(&b, &mut ll, &mut counts, k).expect("mtf");
            seg.invert(&ll, &counts, b.orig_ptr, &mut ref_bwt);
        }
        let open_ok = is_open_block(&b, &r, n, k);
        let ref_fnv = fnv1a(&ref_bwt);
        blocks.push(LoadedBlock {
            n,
            orig_ptr: b.orig_ptr,
            is_open: open_ok,
            takes_runs: takes,
            runs: r,
            ll,
            counts,
            ref_bwt,
            ref_fnv,
        });
        syms = b.syms;
    }
    blocks
}

fn build_m1_block(blk: &LoadedBlock, out: &mut MoveK, s: &mut MoveScratch) {
    if blk.takes_runs {
        build_m1_from_runs(blk.runs.records(), blk.n, out, s);
    } else {
        build_m1_from_ll(&blk.ll, out, s);
    }
}

fn cmd_verify(corpora_dir: &Path) {
    let k = Kernels::detect();
    let files = [
        ("wikidata", corpora_dir.join("wikidata.bz2")),
        ("text", corpora_dir.join("ab/text.bz2")),
        ("random", corpora_dir.join("ab/random.bz2")),
        ("records", corpora_dir.join("ab/records.bz2")),
        ("runs", corpora_dir.join("ab/runs.bz2")),
        ("pattern", corpora_dir.join("ab/pattern.bz2")),
        ("onebyte", corpora_dir.join("ab/onebyte.bz2")),
    ];

    let mut s = MoveScratch::default();
    let mut m1 = MoveK::default();
    let mut m2 = MoveK::default();
    let mut m4 = MoveK::default();
    let mut m8 = MoveK::default();
    let mut m8_bal = MoveK::default();
    let mut soa8 = SoaMoveK::default();
    let mut m16 = Move16::default();
    let mut vm2 = VarMove::default();
    let mut vm4 = VarMove::default();
    let mut out = Vec::new();
    let mut total_blocks = 0usize;
    let mut total_open = 0usize;

    for (name, path) in &files {
        let blocks = load_corpus_blocks(path, k);
        let n_open = blocks.iter().filter(|b| b.is_open).count();
        let n_runs = blocks.iter().filter(|b| b.takes_runs).count();
        for (bi, blk) in blocks.iter().enumerate() {
            build_m1_block(blk, &mut m1, &mut s);
            double_move(&m1, &mut m2, &mut s);
            double_move(&m2, &mut m4, &mut s);
            double_move(&m4, &mut m8, &mut s);
            double_move_8_to_16(&m8, &mut m16, &mut s);

            // Fixed-depth checks
            walk_fixed_1lane(&m1, &m1, blk.orig_ptr, &mut out, &mut s);
            assert_eq!(out, blk.ref_bwt, "{name}[{bi}] m1 1L mismatch");
            walk_fixed_multilane::<8>(&mut m2, &m1, blk.orig_ptr, &mut out, &mut s);
            assert_eq!(out, blk.ref_bwt, "{name}[{bi}] m2 8L mismatch");
            walk_fixed_multilane::<8>(&mut m4, &m1, blk.orig_ptr, &mut out, &mut s);
            assert_eq!(out, blk.ref_bwt, "{name}[{bi}] m4 8L mismatch");
            walk_fixed_1lane(&m8, &m1, blk.orig_ptr, &mut out, &mut s);
            assert_eq!(out, blk.ref_bwt, "{name}[{bi}] m8 1L mismatch");
            walk_fixed_multilane::<8>(&mut m8, &m1, blk.orig_ptr, &mut out, &mut s);
            assert_eq!(out, blk.ref_bwt, "{name}[{bi}] m8 8L mismatch");
            walk_fixed_multilane::<16>(&mut m8, &m1, blk.orig_ptr, &mut out, &mut s);
            assert_eq!(out, blk.ref_bwt, "{name}[{bi}] m8 16L mismatch");

            SoaMoveK::from_packed(&m8, &mut soa8);
            walk_soa_multilane::<8>(&mut soa8, &m1, blk.orig_ptr, &mut out, &mut s);
            assert_eq!(out, blk.ref_bwt, "{name}[{bi}] soa8 8L mismatch");

            walk_move16_multilane::<8>(&mut m16, &m1, blk.orig_ptr, &mut out, &mut s);
            assert_eq!(out, blk.ref_bwt, "{name}[{bi}] m16 8L mismatch");

            m8_bal.n = m8.n;
            m8_bal.k = m8.k;
            m8_bal.bands.clear();
            m8_bal.bands.extend_from_slice(&m8.bands);
            let bst = balance_move(&mut m8_bal, 4, &mut s);
            assert!(bst.max_covered_after <= 8);
            walk_fixed_multilane::<8>(&mut m8_bal, &m1, blk.orig_ptr, &mut out, &mut s);
            assert_eq!(out, blk.ref_bwt, "{name}[{bi}] m8_bal4 8L mismatch");

            // Variable-depth VarMove checks (capped split_cap = 2 & 4 + Theorem 3 d = 9 balance)
            build_varmove_capped(&m1, 8, 2, &mut vm2, &mut s);
            let (mu2, sum2) = vm2.audit_overlap_multiplicity();
            assert_eq!(sum2, blk.n);
            assert!(mu2 <= vm2.max_depth);
            walk_varmove_1lane(&vm2, &m1, blk.orig_ptr, &mut out, &mut s);
            assert_eq!(out, blk.ref_bwt, "{name}[{bi}] vm2 1L mismatch");
            walk_varmove_multilane::<8>(&mut vm2, &m1, blk.orig_ptr, &mut out, &mut s);
            assert_eq!(out, blk.ref_bwt, "{name}[{bi}] vm2 8L mismatch");

            let d_var = vm2.max_depth + 1;
            let vbst = balance_varmove(&mut vm2, d_var, &mut s);
            assert!(vbst.potential_bound_ok);
            assert!(vbst.max_covered_after <= 2 * d_var);
            walk_varmove_multilane::<8>(&mut vm2, &m1, blk.orig_ptr, &mut out, &mut s);
            assert_eq!(out, blk.ref_bwt, "{name}[{bi}] vm2_bal 8L mismatch");

            build_varmove_capped(&m1, 8, 4, &mut vm4, &mut s);
            walk_varmove_multilane::<8>(&mut vm4, &m1, blk.orig_ptr, &mut out, &mut s);
            assert_eq!(out, blk.ref_bwt, "{name}[{bi}] vm4 8L mismatch");
        }
        total_blocks += blocks.len();
        total_open += n_open;
        println!(
            "VERIFY PASS: {name:10} blocks={:3} open={:3} runs={:3} (12/12 arms bit-exact)",
            blocks.len(),
            n_open,
            n_runs
        );
    }
    println!("ALL VERIFY PASS: total_blocks={total_blocks} total_open={total_open}");
}

fn split_wikidata_open(all: Vec<LoadedBlock>) -> (Vec<LoadedBlock>, Vec<LoadedBlock>) {
    let open: Vec<LoadedBlock> = all.into_iter().filter(|b| b.is_open).collect();
    // Deterministic 117 train / 116 held-out split matching #2109/#2257 (first half / second half or even/odd).
    // Note: #2109 split 233 Open blocks into first 117 train, last 116 held-out.
    let split_at = open.len().div_ceil(2);
    let mut train = Vec::with_capacity(split_at);
    let mut heldout = Vec::with_capacity(open.len() - split_at);
    for (i, b) in open.into_iter().enumerate() {
        if i < split_at {
            train.push(b);
        } else {
            heldout.push(b);
        }
    }
    (train, heldout)
}

fn cmd_census(corpora_dir: &Path) {
    let k = Kernels::detect();
    let wiki_all = load_corpus_blocks(&corpora_dir.join("wikidata.bz2"), k);
    let (wiki_train, wiki_heldout) = split_wikidata_open(wiki_all);
    let text = load_corpus_blocks(&corpora_dir.join("ab/text.bz2"), k);
    let random = load_corpus_blocks(&corpora_dir.join("ab/random.bz2"), k);
    let records = load_corpus_blocks(&corpora_dir.join("ab/records.bz2"), k);
    let runs = load_corpus_blocks(&corpora_dir.join("ab/runs.bz2"), k);
    let pattern = load_corpus_blocks(&corpora_dir.join("ab/pattern.bz2"), k);
    let onebyte = load_corpus_blocks(&corpora_dir.join("ab/onebyte.bz2"), k);

    let panels: Vec<(&str, &[LoadedBlock])> = vec![
        ("wiki_train", &wiki_train),
        ("wiki_held", &wiki_heldout),
        ("text", &text),
        ("random", &random),
        ("records", &records),
        ("runs", &runs),
        ("pattern", &pattern),
        ("onebyte", &onebyte),
    ];

    println!("corpus\tblks\tbytes\tr1\tr1_over_n\tr2_over_r1\tr4_over_r1\tr8_over_r1\tr16_over_r1\tm8_bal4_over_r8\tm8_bal2_over_r8\tm8_MB\tm16_MB\tff_m8_unbal\tff_m8_bal4\tff_m8_bal2\tff_m16\tvm2_over_r1\tvm2_mean_k\tvm2_max_mu\tvm2_bal_over_vm2\tff_vm2\tff_vm2_bal");

    let mut s = MoveScratch::default();
    let mut m1 = MoveK::default();
    let mut m2 = MoveK::default();
    let mut m4 = MoveK::default();
    let mut m8 = MoveK::default();
    let mut m16 = Move16::default();
    let mut vm2 = VarMove::default();
    let mut out = Vec::new();

    for (name, blks) in panels {
        let mut tot_n = 0usize;
        let mut tot_r1 = 0usize;
        let mut tot_r2 = 0usize;
        let mut tot_r4 = 0usize;
        let mut tot_r8 = 0usize;
        let mut tot_r16 = 0usize;
        let mut tot_b4 = 0usize;
        let mut tot_b2 = 0usize;
        let mut tot_m8_bytes = 0usize;
        let mut tot_m16_bytes = 0usize;
        let mut ff_m8_u = 0u64;
        let mut ff_m8_4 = 0u64;
        let mut ff_m8_2 = 0u64;
        let mut ff_m16_u = 0u64;
        let mut steps_m8 = 0u64;
        let mut steps_m16 = 0u64;

        let mut tot_vm2 = 0usize;
        let mut tot_vm2_bal = 0usize;
        let mut max_mu = 0usize;
        let mut vm2_steps = 0u64;
        let mut vm2_ff = 0u64;
        let mut vm2_bal_steps = 0u64;
        let mut vm2_bal_ff = 0u64;

        for blk in blks {
            tot_n += blk.n;
            build_m1_block(blk, &mut m1, &mut s);
            double_move(&m1, &mut m2, &mut s);
            double_move(&m2, &mut m4, &mut s);
            double_move(&m4, &mut m8, &mut s);
            double_move_8_to_16(&m8, &mut m16, &mut s);

            tot_r1 += m1.len();
            tot_r2 += m2.len();
            tot_r4 += m4.len();
            tot_r8 += m8.len();
            tot_r16 += m16.nav.len();
            tot_m8_bytes += m8.persistent_bytes();
            tot_m16_bytes += m16.persistent_bytes();

            steps_m8 += (blk.n / 8).max(1) as u64;
            steps_m16 += (blk.n / 16).max(1) as u64;
            ff_m8_u += walk_fixed_1lane(&m8, &m1, blk.orig_ptr, &mut out, &mut s);
            ff_m16_u += walk_move16_multilane::<1>(&mut m16, &m1, blk.orig_ptr, &mut out, &mut s);

            let mut m8_b4 = m8.clone();
            balance_move(&mut m8_b4, 4, &mut s);
            tot_b4 += m8_b4.len();
            ff_m8_4 += walk_fixed_1lane(&m8_b4, &m1, blk.orig_ptr, &mut out, &mut s);

            let mut m8_b2 = m8.clone();
            balance_move(&mut m8_b2, 2, &mut s);
            tot_b2 += m8_b2.len();
            ff_m8_2 += walk_fixed_1lane(&m8_b2, &m1, blk.orig_ptr, &mut out, &mut s);

            build_varmove_capped(&m1, 8, 2, &mut vm2, &mut s);
            tot_vm2 += vm2.bands.len();
            let (mu, _) = vm2.audit_overlap_multiplicity();
            if mu > max_mu {
                max_mu = mu;
            }
            let (st, ff) = walk_varmove_1lane(&vm2, &m1, blk.orig_ptr, &mut out, &mut s);
            vm2_steps += st;
            vm2_ff += ff;

            let d_var = vm2.max_depth + 1;
            balance_varmove(&mut vm2, d_var, &mut s);
            tot_vm2_bal += vm2.bands.len();
            let (st_b, ff_b) = walk_varmove_1lane(&vm2, &m1, blk.orig_ptr, &mut out, &mut s);
            vm2_bal_steps += st_b;
            vm2_bal_ff += ff_b;
        }

        let r1f = tot_r1.max(1) as f64;
        println!(
            "{}\t{}\t{}\t{}\t{:.4}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.2}\t{:.2}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.2}\t{}\t{:.3}\t{:.3}\t{:.3}",
            name,
            blks.len(),
            tot_n,
            tot_r1,
            tot_r1 as f64 / tot_n.max(1) as f64,
            tot_r2 as f64 / r1f,
            tot_r4 as f64 / r1f,
            tot_r8 as f64 / r1f,
            tot_r16 as f64 / r1f,
            tot_b4 as f64 / tot_r8.max(1) as f64,
            tot_b2 as f64 / tot_r8.max(1) as f64,
            tot_m8_bytes as f64 / 1e6,
            tot_m16_bytes as f64 / 1e6,
            ff_m8_u as f64 / steps_m8.max(1) as f64,
            ff_m8_4 as f64 / steps_m8.max(1) as f64,
            ff_m8_2 as f64 / steps_m8.max(1) as f64,
            ff_m16_u as f64 / steps_m16.max(1) as f64,
            tot_vm2 as f64 / r1f,
            tot_n as f64 / vm2_steps.max(1) as f64,
            max_mu,
            tot_vm2_bal as f64 / tot_vm2.max(1) as f64,
            vm2_ff as f64 / vm2_steps.max(1) as f64,
            vm2_bal_ff as f64 / vm2_bal_steps.max(1) as f64,
        );
    }
}

fn evict_l3(buf: &mut [u8]) {
    let mut acc = 0u8;
    for chunk in buf.chunks_mut(64) {
        chunk[0] = chunk[0].wrapping_add(1);
        acc ^= chunk[0];
    }
    std::hint::black_box(acc);
}

fn median_f64(vals: &[f64]) -> f64 {
    let mut v = vals.to_vec();
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        0.5 * (v[n / 2 - 1] + v[n / 2])
    }
}

fn paired_ratio_stats(arm: &[f64], ctrl: &[f64]) -> (f64, f64, f64) {
    let n = arm.len();
    let logs: Vec<f64> = arm
        .iter()
        .zip(ctrl.iter())
        .map(|(&a, &c)| (a / c).ln())
        .collect();
    let mean = logs.iter().sum::<f64>() / n as f64;
    let var = if n > 1 {
        logs.iter().map(|&x| (x - mean) * (x - mean)).sum::<f64>() / (n - 1) as f64
    } else {
        0.0
    };
    // t_{0.975, df} approximation (df = 8..14 -> 2.20..2.31; use exact common values)
    let t_crit = match n {
        0..=2 => 12.706,
        3 => 4.303,
        4 => 3.182,
        5 => 2.776,
        6 => 2.571,
        7 => 2.447,
        8 => 2.365,
        9 => 2.306,
        10 => 2.262,
        11 => 2.228,
        12 => 2.201,
        13 => 2.179,
        _ => 2.145,
    };
    let half = t_crit * (var / n as f64).sqrt();
    (mean.exp(), (mean - half).exp(), (mean + half).exp())
}

fn run_paid_bench(corpus_name: &str, blks: &[LoadedBlock], rounds: usize, cold: bool, k: Kernels) {
    let mut evict = if cold {
        vec![0u8; 64 * 1024 * 1024]
    } else {
        Vec::new()
    };

    let arms = [
        "ctrl_open",
        "ctrl_seg",
        "paid_m4_8l",
        "paid_m8_b4_4lf",
        "paid_m8_b2_4lf",
        "paid_m8_b2_8lf",
        "paid_m16_b4_4lf",
        "paid_m16_b2_4lf",
        "paid_vm2_b_4lf",
        "paid_vm4_b_4lf",
    ];

    let mut cpu_ms: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];
    let mut build_ms: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];
    let mut walk_ms: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];
    let mut wall_ms: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];
    let mut persist_bytes = vec![0usize; arms.len()];

    let mut open = OpenCells::default();
    let mut seg = Segmented::default();
    let mut s = MoveScratch::default();
    let mut m1 = MoveK::default();
    let mut m2 = MoveK::default();
    let mut m4 = MoveK::default();
    let mut m8 = MoveK::default();
    let mut m16 = Move16::default();
    let mut m16_aos = Move16Aos::default();
    let mut vm = VarMove::default();
    let mut out = Vec::new();

    for r in 0..rounds {
        for ai in 0..arms.len() {
            let idx = (ai + r) % arms.len();
            let arm_name = arms[idx];
            if cold {
                evict_l3(&mut evict);
            }
            let t0_cpu = thread_cpu_ns();
            let t0_wall = Instant::now();
            let mut b_ns = 0u64;
            let mut w_ns = 0u64;
            let mut max_persist = 0usize;
            let mut checksum = 0u64;

            for blk in blks {
                match arm_name {
                    "ctrl_open" => {
                        let c0 = thread_cpu_ns();
                        if blk.takes_runs {
                            if !open.invert_runs(&blk.runs, blk.n, blk.orig_ptr, &mut out, k) {
                                seg.invert_runs(&blk.runs, blk.n, blk.orig_ptr, &mut out, k);
                            }
                        } else {
                            seg.invert(&blk.ll, &blk.counts, blk.orig_ptr, &mut out);
                        }
                        w_ns += thread_cpu_ns() - c0;
                    }
                    "ctrl_seg" => {
                        let c0 = thread_cpu_ns();
                        if blk.takes_runs {
                            seg.invert_runs(&blk.runs, blk.n, blk.orig_ptr, &mut out, k);
                        } else {
                            seg.invert(&blk.ll, &blk.counts, blk.orig_ptr, &mut out);
                        }
                        w_ns += thread_cpu_ns() - c0;
                        max_persist = max_persist.max(blk.n * 4);
                    }
                    "paid_m4_8l" => {
                        let c0 = thread_cpu_ns();
                        build_m1_block(blk, &mut m1, &mut s);
                        double_move(&m1, &mut m2, &mut s);
                        double_move(&m2, &mut m4, &mut s);
                        balance_move(&mut m4, 4, &mut s);
                        let c1 = thread_cpu_ns();
                        walk_fixed_multilane::<8>(&mut m4, &m1, blk.orig_ptr, &mut out, &mut s);
                        let c2 = thread_cpu_ns();
                        b_ns += c1 - c0;
                        w_ns += c2 - c1;
                        max_persist = max_persist.max(m4.persistent_bytes());
                    }
                    "paid_m8_b4_4lf" => {
                        let c0 = thread_cpu_ns();
                        build_m1_block(blk, &mut m1, &mut s);
                        double_move(&m1, &mut m2, &mut s);
                        double_move(&m2, &mut m4, &mut s);
                        double_move(&m4, &mut m8, &mut s);
                        balance_move(&mut m8, 4, &mut s);
                        let c1 = thread_cpu_ns();
                        walk_k8_4lane_fast(&mut m8, &m1, blk.orig_ptr, &mut out, &mut s);
                        let c2 = thread_cpu_ns();
                        b_ns += c1 - c0;
                        w_ns += c2 - c1;
                        max_persist = max_persist.max(m8.persistent_bytes());
                    }
                    "paid_m8_b2_4lf" => {
                        let c0 = thread_cpu_ns();
                        build_m1_block(blk, &mut m1, &mut s);
                        double_move(&m1, &mut m2, &mut s);
                        double_move(&m2, &mut m4, &mut s);
                        double_move(&m4, &mut m8, &mut s);
                        balance_move(&mut m8, 2, &mut s);
                        let c1 = thread_cpu_ns();
                        walk_k8_4lane_fast(&mut m8, &m1, blk.orig_ptr, &mut out, &mut s);
                        let c2 = thread_cpu_ns();
                        b_ns += c1 - c0;
                        w_ns += c2 - c1;
                        max_persist = max_persist.max(m8.persistent_bytes());
                    }
                    "paid_m8_b2_8lf" => {
                        let c0 = thread_cpu_ns();
                        build_m1_block(blk, &mut m1, &mut s);
                        double_move(&m1, &mut m2, &mut s);
                        double_move(&m2, &mut m4, &mut s);
                        double_move(&m4, &mut m8, &mut s);
                        balance_move(&mut m8, 2, &mut s);
                        let c1 = thread_cpu_ns();
                        walk_k8_8lane_fast(&mut m8, &m1, blk.orig_ptr, &mut out, &mut s);
                        let c2 = thread_cpu_ns();
                        b_ns += c1 - c0;
                        w_ns += c2 - c1;
                        max_persist = max_persist.max(m8.persistent_bytes());
                    }
                    "paid_m16_b4_4lf" => {
                        let c0 = thread_cpu_ns();
                        build_m1_block(blk, &mut m1, &mut s);
                        double_move(&m1, &mut m2, &mut s);
                        double_move(&m2, &mut m4, &mut s);
                        double_move(&m4, &mut m8, &mut s);
                        double_move_8_to_16(&m8, &mut m16, &mut s);
                        balance_move16(&mut m16, 4, &mut s);
                        Move16Aos::from_move16(&m16, &mut m16_aos);
                        let c1 = thread_cpu_ns();
                        walk_k16_4lane_fast(&mut m16_aos, &m1, blk.orig_ptr, &mut out, &mut s);
                        let c2 = thread_cpu_ns();
                        b_ns += c1 - c0;
                        w_ns += c2 - c1;
                        max_persist = max_persist.max(m16_aos.persistent_bytes());
                    }
                    "paid_m16_b2_4lf" => {
                        let c0 = thread_cpu_ns();
                        build_m1_block(blk, &mut m1, &mut s);
                        double_move(&m1, &mut m2, &mut s);
                        double_move(&m2, &mut m4, &mut s);
                        double_move(&m4, &mut m8, &mut s);
                        double_move_8_to_16(&m8, &mut m16, &mut s);
                        balance_move16(&mut m16, 2, &mut s);
                        Move16Aos::from_move16(&m16, &mut m16_aos);
                        let c1 = thread_cpu_ns();
                        walk_k16_4lane_fast(&mut m16_aos, &m1, blk.orig_ptr, &mut out, &mut s);
                        let c2 = thread_cpu_ns();
                        b_ns += c1 - c0;
                        w_ns += c2 - c1;
                        max_persist = max_persist.max(m16_aos.persistent_bytes());
                    }
                    "paid_vm2_b_4lf" => {
                        let c0 = thread_cpu_ns();
                        build_m1_block(blk, &mut m1, &mut s);
                        build_varmove_capped(&m1, 8, 2, &mut vm, &mut s);
                        let d_var = vm.max_depth + 1;
                        balance_varmove(&mut vm, d_var, &mut s);
                        let c1 = thread_cpu_ns();
                        walk_vm_4lane_fast(&mut vm, &m1, blk.orig_ptr, &mut out, &mut s);
                        let c2 = thread_cpu_ns();
                        b_ns += c1 - c0;
                        w_ns += c2 - c1;
                        max_persist = max_persist.max(vm.persistent_bytes());
                    }
                    "paid_vm4_b_4lf" => {
                        let c0 = thread_cpu_ns();
                        build_m1_block(blk, &mut m1, &mut s);
                        build_varmove_capped(&m1, 8, 4, &mut vm, &mut s);
                        let d_var = vm.max_depth + 1;
                        balance_varmove(&mut vm, d_var, &mut s);
                        let c1 = thread_cpu_ns();
                        walk_vm_4lane_fast(&mut vm, &m1, blk.orig_ptr, &mut out, &mut s);
                        let c2 = thread_cpu_ns();
                        b_ns += c1 - c0;
                        w_ns += c2 - c1;
                        max_persist = max_persist.max(vm.persistent_bytes());
                    }
                    _ => unreachable!(),
                }
                if r == 0 {
                    assert_eq!(fnv1a(&out), blk.ref_fnv, "{arm_name} checksum mismatch");
                }
                checksum ^= out.first().copied().unwrap_or(0) as u64
                    | ((out.last().copied().unwrap_or(0) as u64) << 8);
            }
            std::hint::black_box(checksum);
            let dt_cpu = (thread_cpu_ns() - t0_cpu) as f64 / 1e6;
            let dt_wall = t0_wall.elapsed().as_secs_f64() * 1e3;
            cpu_ms[idx].push(dt_cpu);
            build_ms[idx].push(b_ns as f64 / 1e6);
            walk_ms[idx].push(w_ns as f64 / 1e6);
            wall_ms[idx].push(dt_wall);
            persist_bytes[idx] = persist_bytes[idx].max(max_persist);
        }
    }

    let mode = if cold { "cold64" } else { "warm" };
    println!(
        "\n=== PAID SUITE: {corpus_name} ({} blocks, {mode}, n={rounds}) ===",
        blks.len()
    );
    println!("arm\tmed_cpu_ms\tmin_ms\tmax_ms\tmed_C_ms\tmed_E_ms\tmed_wall_ms\tmax_blk_KiB\tvs_open\tci_open_lo\tci_open_hi\tvs_seg\tci_seg_lo\tci_seg_hi");
    for (i, &arm) in arms.iter().enumerate() {
        let med_cpu = median_f64(&cpu_ms[i]);
        let min_cpu = cpu_ms[i].iter().copied().fold(f64::INFINITY, f64::min);
        let max_cpu = cpu_ms[i].iter().copied().fold(0.0, f64::max);
        let med_c = median_f64(&build_ms[i]);
        let med_e = median_f64(&walk_ms[i]);
        let med_w = median_f64(&wall_ms[i]);
        let (r_open, lo_open, hi_open) = paired_ratio_stats(&cpu_ms[i], &cpu_ms[0]);
        let (r_seg, lo_seg, hi_seg) = paired_ratio_stats(&cpu_ms[i], &cpu_ms[1]);
        println!(
            "{arm}\t{med_cpu:.2}\t{min_cpu:.2}\t{max_cpu:.2}\t{med_c:.2}\t{med_e:.2}\t{med_w:.2}\t{:.1}\t{r_open:.4}\t{lo_open:.4}\t{hi_open:.4}\t{r_seg:.4}\t{lo_seg:.4}\t{hi_seg:.4}",
            persist_bytes[i] as f64 / 1024.0
        );
    }
}

fn run_prebuilt_bench(
    corpus_name: &str,
    blks: &[LoadedBlock],
    rounds: usize,
    cold: bool,
    k: Kernels,
) {
    let mut evict = if cold {
        vec![0u8; 64 * 1024 * 1024]
    } else {
        Vec::new()
    };

    let mut s = MoveScratch::default();
    let mut pre_m1: Vec<MoveK> = Vec::with_capacity(blks.len());
    let mut pre_m8_b4: Vec<(MoveK, Option<PrebuiltPlan>)> = Vec::with_capacity(blks.len());
    let mut pre_m8_b2_4: Vec<(MoveK, Option<PrebuiltPlan>)> = Vec::with_capacity(blks.len());
    let mut pre_m8_b2_8: Vec<(MoveK, Option<PrebuiltPlan>)> = Vec::with_capacity(blks.len());
    let mut pre_m16_b4: Vec<(Move16Aos, Option<PrebuiltPlan>)> = Vec::with_capacity(blks.len());
    let mut pre_m16_b2: Vec<(Move16Aos, Option<PrebuiltPlan>)> = Vec::with_capacity(blks.len());
    let mut pre_vm2_b: Vec<(VarMove, Option<PrebuiltPlan>)> = Vec::with_capacity(blks.len());
    let mut pre_vm4_b: Vec<(VarMove, Option<PrebuiltPlan>)> = Vec::with_capacity(blks.len());

    let mut m2 = MoveK::default();
    let mut m4 = MoveK::default();
    let mut m8 = MoveK::default();
    let mut m16 = Move16::default();
    for blk in blks {
        let mut m1 = MoveK::default();
        build_m1_block(blk, &mut m1, &mut s);
        double_move(&m1, &mut m2, &mut s);
        double_move(&m2, &mut m4, &mut s);
        double_move(&m4, &mut m8, &mut s);

        let mut m8_b4 = m8.clone();
        balance_move(&mut m8_b4, 4, &mut s);
        let p_m8_b4 = PrebuiltPlan::build_for_movek(&mut m8_b4, &m1, blk.orig_ptr, 4, &mut s);

        let mut m8_b2 = m8.clone();
        balance_move(&mut m8_b2, 2, &mut s);
        let mut m8_b2_for8 = m8_b2.clone();
        let p_m8_b2_4 = PrebuiltPlan::build_for_movek(&mut m8_b2, &m1, blk.orig_ptr, 4, &mut s);
        let p_m8_b2_8 =
            PrebuiltPlan::build_for_movek(&mut m8_b2_for8, &m1, blk.orig_ptr, 8, &mut s);

        double_move_8_to_16(&m8, &mut m16, &mut s);
        let mut m16_4 = m16.clone();
        balance_move16(&mut m16_4, 4, &mut s);
        let mut aos4 = Move16Aos::default();
        Move16Aos::from_move16(&m16_4, &mut aos4);
        let p_m16_b4 = PrebuiltPlan::build_for_move16(&mut aos4, &m1, blk.orig_ptr, 4, &mut s);

        let mut m16_2 = m16.clone();
        balance_move16(&mut m16_2, 2, &mut s);
        let mut aos2 = Move16Aos::default();
        Move16Aos::from_move16(&m16_2, &mut aos2);
        let p_m16_b2 = PrebuiltPlan::build_for_move16(&mut aos2, &m1, blk.orig_ptr, 4, &mut s);

        let mut vm2 = VarMove::default();
        build_varmove_capped(&m1, 8, 2, &mut vm2, &mut s);
        let d2 = vm2.max_depth + 1;
        balance_varmove(&mut vm2, d2, &mut s);
        let p_vm2 = PrebuiltPlan::build_for_varmove(&mut vm2, &m1, blk.orig_ptr, 4, &mut s);

        let mut vm4 = VarMove::default();
        build_varmove_capped(&m1, 8, 4, &mut vm4, &mut s);
        let d4 = vm4.max_depth + 1;
        balance_varmove(&mut vm4, d4, &mut s);
        let p_vm4 = PrebuiltPlan::build_for_varmove(&mut vm4, &m1, blk.orig_ptr, 4, &mut s);

        pre_m1.push(m1);
        pre_m8_b4.push((m8_b4, p_m8_b4));
        pre_m8_b2_4.push((m8_b2, p_m8_b2_4));
        pre_m8_b2_8.push((m8_b2_for8, p_m8_b2_8));
        pre_m16_b4.push((aos4, p_m16_b4));
        pre_m16_b2.push((aos2, p_m16_b2));
        pre_vm2_b.push((vm2, p_vm2));
        pre_vm4_b.push((vm4, p_vm4));
    }

    let arms = [
        "ctrl_open_paid",
        "ctrl_seg_paid",
        "pre_m8_b4_4lf",
        "pre_m8_b2_4lf",
        "pre_m8_b2_8lf",
        "pre_m16_b4_4lf",
        "pre_m16_b2_4lf",
        "pre_vm2_b_4lf",
        "pre_vm4_b_4lf",
    ];
    let tot_bytes: Vec<usize> = vec![
        0,
        blks.iter().map(|b| b.n * 4).sum(),
        pre_m8_b4
            .iter()
            .map(|(x, p)| x.persistent_bytes() + p.as_ref().map_or(0, |q| q.metadata_bytes()))
            .sum(),
        pre_m8_b2_4
            .iter()
            .map(|(x, p)| x.persistent_bytes() + p.as_ref().map_or(0, |q| q.metadata_bytes()))
            .sum(),
        pre_m8_b2_8
            .iter()
            .map(|(x, p)| x.persistent_bytes() + p.as_ref().map_or(0, |q| q.metadata_bytes()))
            .sum(),
        pre_m16_b4
            .iter()
            .map(|(x, p)| x.persistent_bytes() + p.as_ref().map_or(0, |q| q.metadata_bytes()))
            .sum(),
        pre_m16_b2
            .iter()
            .map(|(x, p)| x.persistent_bytes() + p.as_ref().map_or(0, |q| q.metadata_bytes()))
            .sum(),
        pre_vm2_b
            .iter()
            .map(|(x, p)| x.persistent_bytes() + p.as_ref().map_or(0, |q| q.metadata_bytes()))
            .sum(),
        pre_vm4_b
            .iter()
            .map(|(x, p)| x.persistent_bytes() + p.as_ref().map_or(0, |q| q.metadata_bytes()))
            .sum(),
    ];

    let mut cpu_ms: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];
    let mut open = OpenCells::default();
    let mut seg = Segmented::default();
    let mut out = Vec::new();

    for r in 0..rounds {
        for ai in 0..arms.len() {
            let idx = (ai + r) % arms.len();
            let arm_name = arms[idx];
            if cold {
                evict_l3(&mut evict);
            }
            let t0 = thread_cpu_ns();
            let mut checksum = 0u64;
            for (bi, blk) in blks.iter().enumerate() {
                match arm_name {
                    "ctrl_open_paid" => {
                        if blk.takes_runs {
                            if !open.invert_runs(&blk.runs, blk.n, blk.orig_ptr, &mut out, k) {
                                seg.invert_runs(&blk.runs, blk.n, blk.orig_ptr, &mut out, k);
                            }
                        } else {
                            seg.invert(&blk.ll, &blk.counts, blk.orig_ptr, &mut out);
                        }
                    }
                    "ctrl_seg_paid" => {
                        if blk.takes_runs {
                            seg.invert_runs(&blk.runs, blk.n, blk.orig_ptr, &mut out, k);
                        } else {
                            seg.invert(&blk.ll, &blk.counts, blk.orig_ptr, &mut out);
                        }
                    }
                    "pre_m8_b4_4lf" => {
                        let (mk, plan) = &mut pre_m8_b4[bi];
                        if let Some(p) = plan {
                            walk_k8_4lane_prebuilt(mk, p, &mut out, &mut s);
                        } else {
                            walk_fixed_1lane(mk, &pre_m1[bi], blk.orig_ptr, &mut out, &mut s);
                        }
                    }
                    "pre_m8_b2_4lf" => {
                        let (mk, plan) = &mut pre_m8_b2_4[bi];
                        if let Some(p) = plan {
                            walk_k8_4lane_prebuilt(mk, p, &mut out, &mut s);
                        } else {
                            walk_fixed_1lane(mk, &pre_m1[bi], blk.orig_ptr, &mut out, &mut s);
                        }
                    }
                    "pre_m8_b2_8lf" => {
                        let (mk, plan) = &mut pre_m8_b2_8[bi];
                        if let Some(p) = plan {
                            walk_k8_8lane_prebuilt(mk, p, &mut out, &mut s);
                        } else {
                            walk_fixed_1lane(mk, &pre_m1[bi], blk.orig_ptr, &mut out, &mut s);
                        }
                    }
                    "pre_m16_b4_4lf" => {
                        let (m16a, plan) = &mut pre_m16_b4[bi];
                        if let Some(p) = plan {
                            walk_k16_4lane_prebuilt(m16a, p, &mut out, &mut s);
                        } else {
                            walk_k16_4lane_fast(m16a, &pre_m1[bi], blk.orig_ptr, &mut out, &mut s);
                        }
                    }
                    "pre_m16_b2_4lf" => {
                        let (m16a, plan) = &mut pre_m16_b2[bi];
                        if let Some(p) = plan {
                            walk_k16_4lane_prebuilt(m16a, p, &mut out, &mut s);
                        } else {
                            walk_k16_4lane_fast(m16a, &pre_m1[bi], blk.orig_ptr, &mut out, &mut s);
                        }
                    }
                    "pre_vm2_b_4lf" => {
                        let (vm, plan) = &mut pre_vm2_b[bi];
                        if let Some(p) = plan {
                            walk_vm_4lane_prebuilt(vm, p, &mut out, &mut s);
                        } else {
                            walk_varmove_1lane(vm, &pre_m1[bi], blk.orig_ptr, &mut out, &mut s);
                        }
                    }
                    "pre_vm4_b_4lf" => {
                        let (vm, plan) = &mut pre_vm4_b[bi];
                        if let Some(p) = plan {
                            walk_vm_4lane_prebuilt(vm, p, &mut out, &mut s);
                        } else {
                            walk_varmove_1lane(vm, &pre_m1[bi], blk.orig_ptr, &mut out, &mut s);
                        }
                    }
                    _ => unreachable!(),
                }
                if r == 0 {
                    assert_eq!(fnv1a(&out), blk.ref_fnv, "{arm_name} checksum mismatch");
                }
                checksum ^= out.first().copied().unwrap_or(0) as u64;
            }
            std::hint::black_box(checksum);
            cpu_ms[idx].push((thread_cpu_ns() - t0) as f64 / 1e6);
        }
    }

    let mode = if cold { "cold64" } else { "warm" };
    println!(
        "\n=== PREBUILT SUITE: {corpus_name} ({} blocks, {mode}, n={rounds}) ===",
        blks.len()
    );
    println!("arm\tmed_cpu_ms\tmin_ms\tmax_ms\ttot_MB\tvs_open_paid\tci_open_lo\tci_open_hi\tvs_seg_paid\tci_seg_lo\tci_seg_hi");
    for (i, &arm) in arms.iter().enumerate() {
        let med_cpu = median_f64(&cpu_ms[i]);
        let min_cpu = cpu_ms[i].iter().copied().fold(f64::INFINITY, f64::min);
        let max_cpu = cpu_ms[i].iter().copied().fold(0.0, f64::max);
        let (r_open, lo_open, hi_open) = paired_ratio_stats(&cpu_ms[i], &cpu_ms[0]);
        let (r_seg, lo_seg, hi_seg) = paired_ratio_stats(&cpu_ms[i], &cpu_ms[1]);
        println!(
            "{arm}\t{med_cpu:.2}\t{min_cpu:.2}\t{max_cpu:.2}\t{:.2}\t{r_open:.4}\t{lo_open:.4}\t{hi_open:.4}\t{r_seg:.4}\t{lo_seg:.4}\t{hi_seg:.4}",
            tot_bytes[i] as f64 / 1e6
        );
    }
}

fn cmd_profile_c(corpora_dir: &Path) {
    let k = Kernels::detect();
    let wiki_all = load_corpus_blocks(&corpora_dir.join("wikidata.bz2"), k);
    let (_wiki_train, wiki_heldout) = split_wikidata_open(wiki_all);
    let text = load_corpus_blocks(&corpora_dir.join("ab/text.bz2"), k);

    let panels: Vec<(&str, &[LoadedBlock])> =
        vec![("wiki_heldout", &wiki_heldout), ("text", &text)];
    let mut s = MoveScratch::default();
    let mut m1 = MoveK::default();
    let mut m2 = MoveK::default();
    let mut m4 = MoveK::default();
    let mut m8 = MoveK::default();
    let mut m16 = Move16::default();
    let mut vm2 = VarMove::default();

    println!("corpus\tm1_ms\td12_ms\td24_ms\td48_ms\td816_ms\tbal8_d4_ms\tbal8_d2_ms\tbal16_d4_ms\tbal16_d2_ms\tvm2_ms\tvm2_bal_ms\trelink2a_48\trelink2b_48\tearly_b4_tot_ms\tlate_b4_tot_ms");
    for (name, blks) in panels {
        let (mut t_m1, mut t_12, mut t_24, mut t_48, mut t_816) = (0u64, 0u64, 0u64, 0u64, 0u64);
        let (mut t_b84, mut t_b82, mut t_b164, mut t_b162) = (0u64, 0u64, 0u64, 0u64);
        let (mut t_vm2, mut t_vm2b) = (0u64, 0u64);
        let (mut r2a_48, mut r2b_48) = (0u64, 0u64);
        let mut t_early_b4 = 0u64;

        for blk in blks {
            let t0 = thread_cpu_ns();
            build_m1_block(blk, &mut m1, &mut s);
            let t1 = thread_cpu_ns();
            double_move(&m1, &mut m2, &mut s);
            let t2 = thread_cpu_ns();
            double_move(&m2, &mut m4, &mut s);
            let t3 = thread_cpu_ns();
            let st48 = double_move(&m4, &mut m8, &mut s);
            let t4 = thread_cpu_ns();
            double_move_8_to_16(&m8, &mut m16, &mut s);
            let t5 = thread_cpu_ns();
            t_m1 += t1 - t0;
            t_12 += t2 - t1;
            t_24 += t3 - t2;
            t_48 += t4 - t3;
            t_816 += t5 - t4;
            r2a_48 += st48.steps_2a;
            r2b_48 += st48.steps_2b;

            let mut m8c = m8.clone();
            let b0 = thread_cpu_ns();
            balance_move(&mut m8c, 4, &mut s);
            t_b84 += thread_cpu_ns() - b0;

            let mut m8c2 = m8.clone();
            let b1 = thread_cpu_ns();
            balance_move(&mut m8c2, 2, &mut s);
            t_b82 += thread_cpu_ns() - b1;

            let mut m16c4 = m16.clone();
            let b2 = thread_cpu_ns();
            balance_move16(&mut m16c4, 4, &mut s);
            t_b164 += thread_cpu_ns() - b2;

            let mut m16c2 = m16.clone();
            let b3 = thread_cpu_ns();
            balance_move16(&mut m16c2, 2, &mut s);
            t_b162 += thread_cpu_ns() - b3;

            let v0 = thread_cpu_ns();
            build_varmove_capped(&m1, 8, 2, &mut vm2, &mut s);
            let v1 = thread_cpu_ns();
            let d_var = vm2.max_depth + 1;
            balance_varmove(&mut vm2, d_var, &mut s);
            let v2 = thread_cpu_ns();
            t_vm2 += v1 - v0;
            t_vm2b += v2 - v1;

            // Early-balanced doubling test: balance m1(d=4) -> double -> double -> double -> balance(d=4)
            let e0 = thread_cpu_ns();
            build_m1_block(blk, &mut m1, &mut s);
            balance_move(&mut m1, 4, &mut s);
            double_move(&m1, &mut m2, &mut s);
            double_move(&m2, &mut m4, &mut s);
            double_move(&m4, &mut m8, &mut s);
            balance_move(&mut m8, 4, &mut s);
            t_early_b4 += thread_cpu_ns() - e0;
        }
        let late_b4 = t_m1 + t_12 + t_24 + t_48 + t_b84;
        println!(
            "{name}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{r2a_48}\t{r2b_48}\t{:.2}\t{:.2}",
            t_m1 as f64 / 1e6,
            t_12 as f64 / 1e6,
            t_24 as f64 / 1e6,
            t_48 as f64 / 1e6,
            t_816 as f64 / 1e6,
            t_b84 as f64 / 1e6,
            t_b82 as f64 / 1e6,
            t_b164 as f64 / 1e6,
            t_b162 as f64 / 1e6,
            t_vm2 as f64 / 1e6,
            t_vm2b as f64 / 1e6,
            t_early_b4 as f64 / 1e6,
            late_b4 as f64 / 1e6,
        );
    }
}

fn cmd_bench(corpora_dir: &Path, rounds: usize, cold: bool, suite: &str, corpus: &str) {
    let k = Kernels::detect();
    if corpus == "wiki" || corpus == "all" {
        let wiki_all = load_corpus_blocks(&corpora_dir.join("wikidata.bz2"), k);
        let (_wiki_train, wiki_heldout) = split_wikidata_open(wiki_all);
        if suite == "prebuilt" || suite == "all" {
            run_prebuilt_bench("wiki_heldout", &wiki_heldout, rounds, cold, k);
        }
        if suite == "paid" || suite == "all" {
            run_paid_bench("wiki_heldout", &wiki_heldout, rounds, cold, k);
        }
    }
    if corpus == "text" || corpus == "all" {
        let text = load_corpus_blocks(&corpora_dir.join("ab/text.bz2"), k);
        if suite == "prebuilt" || suite == "all" {
            run_prebuilt_bench("text", &text, rounds, cold, k);
        }
        if suite == "paid" || suite == "all" {
            run_paid_bench("text", &text, rounds, cold, k);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!(
            "Usage: move-doubling-band-walk <build-wikidata|verify|census|profile-c|bench> ..."
        );
        std::process::exit(2);
    }
    match args[1].as_str() {
        "build-wikidata" => {
            cmd_build_wikidata(Path::new(&args[2]), Path::new(&args[3]));
        }
        "verify" => {
            cmd_verify(Path::new(&args[2]));
        }
        "census" => {
            cmd_census(Path::new(&args[2]));
        }
        "profile-c" => {
            cmd_profile_c(Path::new(&args[2]));
        }
        "bench" => {
            let dir = Path::new(&args[2]);
            let mut rounds = 9usize;
            let mut cold = false;
            let mut suite = "all".to_string();
            let mut corpus = "all".to_string();
            let mut i = 3;
            while i < args.len() {
                match args[i].as_str() {
                    "--rounds" => {
                        rounds = args[i + 1].parse().unwrap();
                        i += 2;
                    }
                    "--cache" => {
                        cold = args[i + 1] == "cold";
                        i += 2;
                    }
                    "--suite" => {
                        suite = args[i + 1].clone();
                        i += 2;
                    }
                    "--corpus" => {
                        corpus = args[i + 1].clone();
                        i += 2;
                    }
                    other => panic!("unknown arg {other}"),
                }
            }
            cmd_bench(dir, rounds, cold, &suite, &corpus);
        }
        other => panic!("unknown subcommand {other}"),
    }
}
