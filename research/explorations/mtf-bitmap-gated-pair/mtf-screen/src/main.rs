mod arms;
mod r3;

use arms::{BlockInput, OutSummary, Scratch};
use mibz2::bits::Bits;
use mibz2::block::{read_item, Item};
use std::time::Instant;

type ArmFn = unsafe fn(&BlockInput, &mut Scratch) -> Option<usize>;

const ARMS: &[(&str, ArmFn)] = &[
    ("A_verbatim", arms::arm_a_verbatim),
    ("R2_64b_r2ref", arms::arm_r2_word32_and_word16_comp),
    ("S1_64b_cold", r3::arm_s1_64b_cold),
    ("S2_64b_v3b", r3::arm_s2_64b_v3b),
    ("S3_64b_pair_nocheck", r3::arm_s3_64b_pair_nocheck),
    ("S4_32b_comp_lt33", r3::arm_s4_32b_comp_lt33),
    ("S5_32b_v3b", r3::arm_s5_32b_v3b),
    ("S6_16b_comp_lt33", r3::arm_s6_16b_comp_lt33),
    ("S7_32b_comp_only", r3::arm_s7_32b_comp_only),
    ("S8_16b_comp_only", r3::arm_s8_16b_comp_only),
];

fn load_blocks(path: &str) -> Vec<BlockInput> {
    let data = std::fs::read(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut level = 9u32;
    let mut bit = 32u64;
    let mut syms = Vec::new();
    let mut out = Vec::new();
    loop {
        let mut br = Bits::at(&data, bit);
        match read_item(&mut br, level, syms) {
            Ok(Item::Block(b)) => {
                let end = br.bit_pos();
                let body = &b.syms[..b.syms.len().saturating_sub(1)];
                if b.syms.last() == Some(&b.eob) && body.iter().all(|&s| s < 256) {
                    out.push(BlockInput {
                        syms: body.iter().map(|&s| s as u8).collect(),
                        s2u: b.seq_to_unseq,
                        max_len: b.max_len,
                        eob: b.eob,
                    });
                }
                syms = b.syms;
                bit = end;
            }
            Ok(Item::End(_)) => {
                let end = br.bit_pos();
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
            Err(_) => break,
        }
    }
    out
}

fn synthetic_cases() -> Vec<BlockInput> {
    let s2u: [u8; 256] = std::array::from_fn(|i| i as u8);
    let mut cases = Vec::new();
    let mk = |syms: Vec<u8>, max_len: usize, eob: u16| BlockInput {
        syms,
        s2u,
        max_len,
        eob,
    };
    cases.push(mk(vec![], 1000, 257));
    cases.push(mk(vec![0; 10], 10000, 257)); // all RUNA
    cases.push(mk(vec![1; 10], 10000, 257)); // all RUNB
    cases.push(mk(vec![0; 22], 1 << 24, 257)); // refusal: open run > 21
    cases.push(mk(vec![2; 128], 1000, 257)); // long pure eq2 across 64-word boundary
    cases.push(mk(vec![2; 63], 1000, 257));
    cases.push(mk(vec![2; 64], 1000, 257));
    cases.push(mk(vec![2; 65], 1000, 257));
    cases.push(mk(vec![16; 130], 1000, 257)); // boundary s==16
    cases.push(mk(vec![17; 130], 1000, 257)); // boundary s==17
    cases.push(mk(vec![32; 130], 1000, 257)); // boundary s==32
    cases.push(mk(vec![33; 130], 1000, 257)); // boundary s==33
    cases.push(mk(vec![255; 130], 1000, 257)); // max s==255
    cases.push(mk(vec![2, 3, 16, 17, 32, 33, 255, 2, 2, 2, 0, 1, 2, 3, 4], 10000, 257));
    cases.push(mk(vec![2; 100].into_iter().chain(vec![0; 8]).chain(vec![2; 10]).collect(), 100000, 257)); // run > 127
    cases.push(mk(vec![2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3], 1 << 25, 257)); // span > 22
    cases.push(mk(vec![2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16], 100, 257));
    cases.push(mk(vec![2; 10].into_iter().chain(vec![0]).chain(vec![3; 10]).collect(), 10, 257)); // max_len overflow
    // Pseudo-random mix hitting word edges (62, 63, 64, 65) with s in 0..=255
    let mut seed = 0x1234_5678_9abc_def0u64;
    let mut rng = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for _ in 0..200 {
        let len = (rng() % 200) as usize;
        let mut v = Vec::with_capacity(len);
        for _ in 0..len {
            let r = rng() % 100;
            let s = if r < 25 {
                (rng() % 2) as u8
            } else if r < 80 {
                (2 + rng() % 15) as u8 // 2..=16
            } else if r < 95 {
                (17 + rng() % 16) as u8 // 17..=32
            } else {
                (33 + rng() % 223) as u8 // 33..=255
            };
            v.push(s);
        }
        cases.push(mk(v, 900_000, 257));
    }
    cases
}

fn verify_corpus(name: &str, blocks: &[BlockInput]) {
    let mut ref_s = Scratch::default();
    let mut cand_s = Scratch::default();
    let mut ref_outs: Vec<OutSummary> = Vec::with_capacity(blocks.len());
    for b in blocks {
        let ret = unsafe { arms::arm_a_verbatim(b, &mut ref_s) };
        ref_outs.push(ref_s.snapshot(ret));
    }
    for &(arm_name, f) in &ARMS[1..] {
        for (idx, (b, want)) in blocks.iter().zip(&ref_outs).enumerate() {
            // Dirty scratch between blocks
            cand_s.lit.fill(u64::MAX);
            cand_s.one.fill(u64::MAX);
            cand_s.extra.fill(u64::MAX);
            cand_s.runs.fill(u16::MAX);
            cand_s.counts.fill(u32::MAX);
            let ret = unsafe { f(b, &mut cand_s) };
            let got = cand_s.snapshot(ret);
            if got.ret != want.ret
                || (want.ret.is_some()
                    && (got.len != want.len
                        || got.trusted != want.trusted
                        || got.injective != want.injective
                        || got.counts != want.counts
                        || got.runs != want.runs))
            {
                eprintln!(
                    "MISMATCH {arm_name} on {name} block {idx} (syms_len={}): ret {:?} vs {:?}, len {} vs {}, runs {} vs {}",
                    b.syms.len(),
                    got.ret,
                    want.ret,
                    got.len,
                    want.len,
                    got.runs.len(),
                    want.runs.len()
                );
                if got.runs.len() == want.runs.len() {
                    for (k, (&gr, &wr)) in got.runs.iter().zip(&want.runs).enumerate() {
                        if gr != wr {
                            eprintln!("  first diff at rec {k}: got=({},{}) want=({},{})", gr >> 8, gr & 0xff, wr >> 8, wr & 0xff);
                            break;
                        }
                    }
                }
                std::process::exit(1);
            }
        }
    }
    println!("VERIFIED {name}: {} blocks x {} arms exact", blocks.len(), ARMS.len());
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        0.5 * (v[n / 2 - 1] + v[n / 2])
    }
}

fn time_corpus(name: &str, blocks: &[BlockInput], rounds: usize) {
    let n_arms = ARMS.len();
    let mut scratches: Vec<Scratch> = (0..n_arms).map(|_| Scratch::default()).collect();
    let mut times = vec![vec![0.0f64; rounds]; n_arms];
    // 2 warmup rounds
    for _ in 0..2 {
        for (ai, &(_, f)) in ARMS.iter().enumerate() {
            let mut sum = 0usize;
            for b in blocks {
                sum = sum.wrapping_add(unsafe { f(b, &mut scratches[ai]) }.unwrap_or(0));
            }
            std::hint::black_box(sum);
        }
    }
    // Interleaved rotated rounds
    for r in 0..rounds {
        for off in 0..n_arms {
            let ai = (r + off) % n_arms;
            let f = ARMS[ai].1;
            let sc = &mut scratches[ai];
            let t0 = Instant::now();
            let mut sum = 0usize;
            for b in blocks {
                sum = sum.wrapping_add(unsafe { f(b, sc) }.unwrap_or(0));
            }
            let dt = t0.elapsed().as_secs_f64() * 1000.0;
            std::hint::black_box(sum);
            times[ai][r] = dt;
        }
    }
    let a_med = median(times[0].clone());
    println!("=== TIMING {name} ({} blocks, {rounds} rotated rounds) ===", blocks.len());
    println!("{:22} {:>9} {:>9} {:>9} {:>9} {:>8}", "arm", "med_ms", "ratio", "min_r", "max_r", "wins");
    for (ai, &(aname, _)) in ARMS.iter().enumerate() {
        let med = median(times[ai].clone());
        let ratios: Vec<f64> = times[ai].iter().zip(&times[0]).map(|(x, a)| x / a).collect();
        let rmed = median(ratios.clone());
        let rmin = ratios.iter().cloned().fold(f64::INFINITY, f64::min);
        let rmax = ratios.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        let wins = ratios.iter().filter(|&&r| r < 1.0).count();
        println!(
            "{aname:22} {:>9.3} {:>9.4} {:>9.4} {:>9.4} {:>4}/{rounds}",
            med,
            if ai == 0 { 1.0 } else { rmed },
            if ai == 0 { 1.0 } else { rmin },
            if ai == 0 { 1.0 } else { rmax },
            wins
        );
    }
    let _ = a_med;
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "verify" => {
            verify_corpus("synthetic", &synthetic_cases());
            for path in &args[2..] {
                let blocks = load_blocks(path);
                verify_corpus(path, &blocks);
            }
        }
        "time" => {
            let path = &args[2];
            let rounds: usize = args.get(3).map_or(15, |s| s.parse().unwrap());
            let blocks = load_blocks(path);
            time_corpus(path, &blocks, rounds);
        }
        "run" => {
            let path = &args[2];
            let arm_name = &args[3];
            let &(_, f) = ARMS.iter().find(|&&(n, _)| n == arm_name).expect("unknown arm");
            let blocks = load_blocks(path);
            let mut sc = Scratch::default();
            let mut sum = 0usize;
            for b in &blocks {
                sum = sum.wrapping_add(unsafe { f(b, &mut sc) }.unwrap_or(0));
            }
            println!("{arm_name} ({} blocks): checksum={sum}", blocks.len());
        }
        other => panic!("unknown cmd {other}"),
    }
}
