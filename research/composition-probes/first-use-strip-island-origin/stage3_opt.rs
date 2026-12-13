#![forbid(unsafe_code)]

mod diagonal;
mod firstuse_4lane;
mod firstuse_opt;

use firstuse_4lane::thread_cpu_ns;
use firstuse_opt::{OptFirstUseH, OptHStats};
use mibz2::{
    bits::Bits,
    block::{read_item, Item, Symbols},
    bwt::{InverseBwt, OpenCells},
    runs::{front, Runs},
    Kernels,
};
use std::time::Instant;

#[inline(never)]
fn fold_u64(mut a: u64, bytes: &[u8]) -> u64 {
    let mut words = bytes.chunks_exact(8);
    for w in &mut words {
        a = a.wrapping_add(u64::from_le_bytes(w.try_into().unwrap()));
    }
    for &x in words.remainder() {
        a = a.wrapping_add(u64::from(x));
    }
    a
}

fn scan_blocks(data: &[u8]) -> (Vec<Symbols>, Vec<(usize, u32)>) {
    let mut blocks = Vec::new();
    let mut stream_ends = Vec::new();
    let mut pos = 0usize;
    while pos < data.len() {
        assert_eq!(&data[pos..pos + 3], b"BZh");
        let level = u32::from(data[pos + 3] - b'0');
        let mut br = Bits::at(data, 8 * (pos as u64 + 4));
        loop {
            match read_item(&mut br, level, Vec::new()).unwrap() {
                Item::Block(b) => blocks.push(b),
                Item::End(crc) => {
                    stream_ends.push((blocks.len(), crc));
                    break;
                }
            }
        }
        pos = br.bit_pos().div_ceil(8) as usize;
    }
    (blocks, stream_ends)
}

#[derive(Default, Clone, Copy)]
struct Led {
    front_cpu: u64,
    inv_cpu: u64,
    unrle_cpu: u64,
    crc_cpu: u64,
    total_cpu: u64,
    total_wall: u64,
    scratch: usize,
    fold: u64,
}

fn run_b0(blocks: &[Symbols], ends: &[(usize, u32)], ref_bytes: Option<&[u8]>, k: Kernels) -> Led {
    let mut open = OpenCells::default();
    let mut runs = Runs::default();
    let mut pre = Vec::with_capacity(900_000);
    let mut post = Vec::with_capacity(950_000);
    let mut led = Led::default();
    let mut combined = 0u32;
    let mut ei = 0usize;
    let mut op = 0usize;
    let tw = Instant::now();
    let tc = thread_cpu_ns();
    for (bi, b) in blocks.iter().enumerate() {
        let c0 = thread_cpu_ns();
        let n = front(b, &mut runs, k).unwrap();
        let c1 = thread_cpu_ns();
        pre.clear();
        assert!(open.invert_runs(&runs, n, b.orig_ptr, &mut pre, k));
        let c2 = thread_cpu_ns();
        post.clear();
        mibz2::rle::unrle(&pre, &mut post, k).unwrap();
        let c3 = thread_cpu_ns();
        let crc = mibz2::crc::crc32(&post, k);
        assert_eq!(crc, b.crc);
        led.fold = fold_u64(led.fold, std::hint::black_box(&post));
        let c4 = thread_cpu_ns();
        led.front_cpu += c1 - c0;
        led.inv_cpu += c2 - c1;
        led.unrle_cpu += c3 - c2;
        led.crc_cpu += c4 - c3;
        combined = combined.rotate_left(1) ^ crc;
        if ei < ends.len() && ends[ei].0 == bi + 1 {
            assert_eq!(combined, ends[ei].1);
            combined = 0;
            ei += 1;
        }
        if let Some(r) = ref_bytes {
            assert_eq!(&post[..], &r[op..op + post.len()]);
            op += post.len();
        }
    }
    led.total_cpu = thread_cpu_ns() - tc;
    led.total_wall = tw.elapsed().as_nanos() as u64;
    led.scratch = pre.capacity() + post.capacity();
    led
}

fn run_opt<const H: u32, const SHIFT: usize, const TIME_STAGES: bool>(
    blocks: &[Symbols],
    ends: &[(usize, u32)],
    ref_bytes: Option<&[u8]>,
    k: Kernels,
) -> (Led, OptHStats) {
    let mut eng = OptFirstUseH::new();
    let mut runs = Runs::default();
    let mut pre = Vec::with_capacity(900_000);
    let mut post = Vec::with_capacity(950_000);
    let mut led = Led::default();
    let mut agg = OptHStats::default();
    let mut combined = 0u32;
    let mut ei = 0usize;
    let mut op = 0usize;
    let tw = Instant::now();
    let tc = thread_cpu_ns();
    for (bi, b) in blocks.iter().enumerate() {
        let c0 = thread_cpu_ns();
        let n = front(b, &mut runs, k).unwrap();
        let c1 = thread_cpu_ns();
        eng.invert_records::<H, SHIFT, TIME_STAGES>(
            runs.records(),
            n,
            b.orig_ptr,
            &mut pre,
            if TIME_STAGES { Some(&mut agg) } else { None },
        );
        let c2 = thread_cpu_ns();
        post.clear();
        mibz2::rle::unrle(&pre, &mut post, k).unwrap();
        let c3 = thread_cpu_ns();
        let crc = mibz2::crc::crc32(&post, k);
        assert_eq!(crc, b.crc, "Opt(H={H}) CRC mismatch block {bi}");
        led.fold = fold_u64(led.fold, std::hint::black_box(&post));
        let c4 = thread_cpu_ns();
        led.front_cpu += c1 - c0;
        led.inv_cpu += c2 - c1;
        led.unrle_cpu += c3 - c2;
        led.crc_cpu += c4 - c3;
        combined = combined.rotate_left(1) ^ crc;
        if ei < ends.len() && ends[ei].0 == bi + 1 {
            assert_eq!(combined, ends[ei].1);
            combined = 0;
            ei += 1;
        }
        if let Some(r) = ref_bytes {
            assert_eq!(&post[..], &r[op..op + post.len()], "Opt(H={H}) byte mismatch block {bi}");
            op += post.len();
        }
    }
    led.total_cpu = thread_cpu_ns() - tc;
    led.total_wall = tw.elapsed().as_nanos() as u64;
    led.scratch = agg.peak_scratch_bytes + pre.capacity() + post.capacity();
    (led, agg)
}

fn med(v: &mut [u64]) -> f64 {
    v.sort_unstable();
    v[v.len() / 2] as f64 / 1e6
}

fn summarize(name: &str, r: &[Led], b0_med: f64, b0_inv: f64) {
    let mut t: Vec<u64> = r.iter().map(|x| x.total_cpu).collect();
    let mut f: Vec<u64> = r.iter().map(|x| x.front_cpu).collect();
    let mut i: Vec<u64> = r.iter().map(|x| x.inv_cpu).collect();
    let mut u: Vec<u64> = r.iter().map(|x| x.unrle_cpu).collect();
    let mut c: Vec<u64> = r.iter().map(|x| x.crc_cpu).collect();
    let min_t = *t.iter().min().unwrap() as f64 / 1e6;
    let max_t = *t.iter().max().unwrap() as f64 / 1e6;
    let mt = med(&mut t);
    let mi = med(&mut i);
    println!(
        "{name:<20} total={mt:6.2}ms [{min_t:6.2}..{max_t:6.2}] ({:.3}x B0) | fr={:5.1} inv={mi:6.2} ({:.3}x B0_inv) unrle={:4.1} crc={:4.1}",
        mt / b0_med,
        med(&mut f),
        mi / b0_inv,
        med(&mut u),
        med(&mut c),
    );
}

fn main() {
    let path = std::env::args().nth(1).unwrap();
    let k = Kernels::detect();
    let data = std::fs::read(&path).unwrap();
    let ref_bytes = mibz2::decode(&data).unwrap();
    let (blocks, ends) = scan_blocks(&data);

    // Warmup + exact parity + internal CPU stage breakdown
    let b0_w = run_b0(&blocks, &ends, Some(&ref_bytes), k);
    let (o8, s8) = run_opt::<8, 8, true>(&blocks, &ends, Some(&ref_bytes), k);
    let (o16_7, s16_7) = run_opt::<16, 7, true>(&blocks, &ends, Some(&ref_bytes), k);
    let (o16_8, s16_8) = run_opt::<16, 8, true>(&blocks, &ends, Some(&ref_bytes), k);
    let (o16_9, s16_9) = run_opt::<16, 9, true>(&blocks, &ends, Some(&ref_bytes), k);
    let (o24, s24) = run_opt::<24, 8, true>(&blocks, &ends, Some(&ref_bytes), k);
    let (o32, s32) = run_opt::<32, 8, true>(&blocks, &ends, Some(&ref_bytes), k);
    for f in [o8.fold, o16_7.fold, o16_8.fold, o16_9.fold, o24.fold, o32.fold] {
        assert_eq!(b0_w.fold, f);
    }
    println!("STAGE3_PARITY_PASS fold={}", b0_w.fold);
    for (lbl, st) in [
        ("Opt_h8_S8", s8),
        ("Opt_h16_S7", s16_7),
        ("Opt_h16_S8", s16_8),
        ("Opt_h16_S9", s16_9),
        ("Opt_h24_S8", s24),
        ("Opt_h32_S8", s32),
    ] {
        println!(
            "{lbl:<12} m={:8} thick={:7} strips={:7} bands={:7} pool={:5.2}MB 4l={:3}/431 scratch={:4.2}MB | pass1={:5.1} prep={:4.1} acq={:5.1} tbl={:5.1} emit={:5.1} ms",
            st.m, st.thick_recs, st.strips, st.bands, st.pool_bytes as f64 / 1e6,
            st.four_lane_blocks, st.peak_scratch_bytes as f64 / (1024.0 * 1024.0),
            st.pass1_ns as f64 / 1e6, st.prep_ns as f64 / 1e6,
            st.acq_ns as f64 / 1e6, st.tbl_ns as f64 / 1e6, st.emit_ns as f64 / 1e6
        );
    }

    // 7 interleaved paired rounds (no per-stage schedstat overhead)
    let (mut rb0, mut r8, mut r16_7, mut r16_8, mut r16_9, mut r24, mut r32) =
        (vec![], vec![], vec![], vec![], vec![], vec![], vec![]);
    println!("\n=== 7 INTERLEAVED PAIRED ROUNDS (EXACT THREAD CPU MS) ===");
    for r in 0..7 {
        let b0 = run_b0(&blocks, &ends, None, k);
        let (x8, _) = run_opt::<8, 8, false>(&blocks, &ends, None, k);
        let (x16_7, _) = run_opt::<16, 7, false>(&blocks, &ends, None, k);
        let (x16_8, _) = run_opt::<16, 8, false>(&blocks, &ends, None, k);
        let (x16_9, _) = run_opt::<16, 9, false>(&blocks, &ends, None, k);
        let (x24, _) = run_opt::<24, 8, false>(&blocks, &ends, None, k);
        let (x32, _) = run_opt::<32, 8, false>(&blocks, &ends, None, k);
        println!(
            "round {r}: B0={:.1} | Opt_h8={:.1} Opt_h16(S7)={:.1} Opt_h16(S8)={:.1} Opt_h16(S9)={:.1} Opt_h24={:.1} Opt_h32={:.1} ms",
            b0.total_cpu as f64 / 1e6,
            x8.total_cpu as f64 / 1e6,
            x16_7.total_cpu as f64 / 1e6,
            x16_8.total_cpu as f64 / 1e6,
            x16_9.total_cpu as f64 / 1e6,
            x24.total_cpu as f64 / 1e6,
            x32.total_cpu as f64 / 1e6,
        );
        rb0.push(b0);
        r8.push(x8);
        r16_7.push(x16_7);
        r16_8.push(x16_8);
        r16_9.push(x16_9);
        r24.push(x24);
        r32.push(x32);
    }

    let mut b0t: Vec<u64> = rb0.iter().map(|x| x.total_cpu).collect();
    let mut b0i: Vec<u64> = rb0.iter().map(|x| x.inv_cpu).collect();
    let b0_med = med(&mut b0t);
    let b0_inv = med(&mut b0i);
    println!("\n=== STAGE-3 MEDIAN CPU LEDGER (7 ROUNDS, 431 WIKIDATA BLOCKS, 1T) ===");
    summarize("B0_open_paid", &rb0, b0_med, b0_inv);
    summarize("F3_opt_h8_S8", &r8, b0_med, b0_inv);
    summarize("F3_opt_h16_S7", &r16_7, b0_med, b0_inv);
    summarize("F3_opt_h16_S8", &r16_8, b0_med, b0_inv);
    summarize("F3_opt_h16_S9", &r16_9, b0_med, b0_inv);
    summarize("F3_opt_h24_S8", &r24, b0_med, b0_inv);
    summarize("F3_opt_h32_S8", &r32, b0_med, b0_inv);
}
