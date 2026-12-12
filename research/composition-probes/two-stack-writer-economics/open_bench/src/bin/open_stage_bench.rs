use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{
    bwt, crc, decode, decode_parallel, decode_with, ideal, rle, scan_oracle, Kernels, StreamDecoder,
};
use mibz2_rle_crc::fold_words;
use std::env;
use std::fs;
use std::time::Instant;

#[repr(C)]
struct Timespec {
    tv_sec: i64,
    tv_nsec: i64,
}

const CLOCK_THREAD_CPUTIME_ID: i32 = 3;

extern "C" {
    fn clock_gettime(clk_id: i32, tp: *mut Timespec) -> i32;
}

#[inline]
fn thread_cpu_ns() -> i64 {
    let mut ts = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    unsafe {
        let rc = clock_gettime(CLOCK_THREAD_CPUTIME_ID, &mut ts);
        assert_eq!(rc, 0);
    }
    ts.tv_sec * 1_000_000_000 + ts.tv_nsec
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        0.5 * (v[n / 2 - 1] + v[n / 2])
    }
}

fn decode_workers_open(data: &[u8], threads: usize, k: Kernels) -> Vec<u8> {
    let dec = StreamDecoder::workers(threads, 4 * threads.max(1), k, true);
    let mut out = Vec::with_capacity(data.len().saturating_mul(18));
    std::thread::scope(|s| {
        s.spawn(|| {
            for c in data.chunks(4 << 20) {
                let mut chunk = dec.spare();
                chunk.clear();
                chunk.extend_from_slice(c);
                if dec.write(chunk).is_err() {
                    return;
                }
            }
            dec.close();
        });
        let mut spent = Vec::new();
        loop {
            match dec.read_block(spent).unwrap() {
                None => break,
                Some(b) => {
                    out.extend_from_slice(&b);
                    spent = b;
                }
            }
        }
        dec.cancel();
    });
    out
}

fn time_rounds_cpu<F: FnMut() -> Vec<u8>>(
    label: &str,
    rounds: usize,
    expected: &[u8],
    expected_fold: u64,
    mut f: F,
) -> (f64, f64, f64) {
    let warm = f();
    assert_eq!(warm.len(), expected.len(), "{label}: len mismatch");
    assert_eq!(warm.as_slice(), expected, "{label}: byte mismatch");
    assert_eq!(fold_words(&warm), expected_fold, "{label}: fold mismatch");
    drop(warm);

    let mut times = Vec::with_capacity(rounds);
    for _ in 0..rounds {
        let t0 = thread_cpu_ns();
        let out = f();
        let dt = (thread_cpu_ns() - t0) as f64 / 1e6;
        assert_eq!(fold_words(&out), expected_fold, "{label}: fold mismatch");
        times.push(dt);
    }
    let min_v = times.iter().cloned().fold(f64::INFINITY, f64::min);
    let max_v = times.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    (median(times), min_v, max_v)
}

fn time_rounds_wall<F: FnMut() -> Vec<u8>>(
    label: &str,
    rounds: usize,
    expected: &[u8],
    expected_fold: u64,
    mut f: F,
) -> (f64, f64, f64) {
    let warm = f();
    assert_eq!(warm.len(), expected.len(), "{label}: len mismatch");
    assert_eq!(warm.as_slice(), expected, "{label}: byte mismatch");
    assert_eq!(fold_words(&warm), expected_fold, "{label}: fold mismatch");
    drop(warm);

    let mut times = Vec::with_capacity(rounds);
    for _ in 0..rounds {
        let t0 = Instant::now();
        let out = f();
        let dt = t0.elapsed().as_secs_f64() * 1e3;
        assert_eq!(fold_words(&out), expected_fold, "{label}: fold mismatch");
        times.push(dt);
    }
    let min_v = times.iter().cloned().fold(f64::INFINITY, f64::min);
    let max_v = times.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    (median(times), min_v, max_v)
}

fn reset_all_real() {
    scan_oracle::set_mode(scan_oracle::Mode::Scan);
    ideal::mtf::set_mode(ideal::Mode::Real);
    ideal::construction::set_mode(ideal::Mode::Real);
    ideal::rle1::set_mode(ideal::Mode::Real);
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 4 {
        eprintln!("usage: open_stage_bench <bz2> <plain> <rounds>");
        std::process::exit(2);
    }
    let bz2 = fs::read(&args[1]).expect("read bz2");
    let expected = fs::read(&args[2]).expect("read plain");
    let rounds: usize = args[3].parse().expect("rounds");
    let expected_fold = fold_words(&expected);
    let k = Kernels::detect();

    eprintln!(
        "Kernels: avx2={} clmul={} | bz2={} B | plain={} B | rounds={}",
        k.avx2(),
        k.clmul(),
        bz2.len(),
        expected.len(),
        rounds
    );

    // Record exact OpenCells built store size via StreamDecoder::workers(1, 4, k, true)
    scan_oracle::clear_store();
    ideal::mtf::clear_store();
    ideal::construction::clear_store();
    ideal::rle1::clear_store();
    scan_oracle::set_mode(scan_oracle::Mode::Record);
    ideal::mtf::set_mode(ideal::Mode::Record);
    ideal::construction::set_mode(ideal::Mode::Record);
    ideal::rle1::set_mode(ideal::Mode::Record);
    let rec = decode_workers_open(&bz2, 1, k);
    assert_eq!(rec.as_slice(), expected.as_slice());
    drop(rec);
    let (c_blocks, c_unique, open_store_bytes, _, _) = ideal::construction::store_size();
    let (_, _, mtf_bytes, _, _) = ideal::mtf::store_size();
    let (_, _, scan_bytes, _, _) = scan_oracle::store_size();
    eprintln!(
        "Recorded OpenCells store: scan={} B, mtf={} B, open_built={} B (blocks={} unique={})",
        scan_bytes, mtf_bytes, open_store_bytes, c_blocks, c_unique
    );
    reset_all_real();

    println!("arm,clock,median_ms,min_ms,max_ms,scan_ms,construct_ms,walk_ms,rle_crc_deliver_ms,open_store_bytes,notes");

    // 1. Shipped 1T decode (EagerCells), thread CPU time
    let (med, min_v, max_v) =
        time_rounds_cpu("decode_cells_1t", rounds, &expected, expected_fold, || {
            decode(&bz2).unwrap()
        });
    println!(
        "mibz2_decode_cells_1t,thread_cpu,{:.2},{:.2},{:.2},0,0,0,0,0,shipped 1T decode (EagerCells)",
        med, min_v, max_v
    );

    // 2. 1T OpenCells full end-to-end (decode_with::<OpenCells>), thread CPU time
    //    Note: ideal::construction PhaseStats uses Instant::now() (wall), so we ALSO
    //    measure construct+walk+rle via single-threaded CLOCK_THREAD_CPUTIME_ID below.
    let mut c_wall_v = Vec::new();
    let mut w_wall_v = Vec::new();
    let mut last_st = ideal::construction::PhaseStats::default();
    let (open_full_cpu, min_v, max_v) =
        time_rounds_cpu("open_1t_full", rounds, &expected, expected_fold, || {
            ideal::construction::reset_phase_stats();
            let out = decode_with::<bwt::OpenCells>(&bz2, k).unwrap();
            let st = ideal::construction::take_phase_stats();
            c_wall_v.push((st.construct_admitted_ns + st.construct_refused_ns) as f64 / 1e6);
            w_wall_v.push(st.walk_ns as f64 / 1e6);
            last_st = st;
            out
        });
    // Use min of wall PhaseStats as least-preempted indicator alongside thread_cpu total
    let c_min = c_wall_v[1..].iter().cloned().fold(f64::INFINITY, f64::min);
    let w_min = w_wall_v[1..].iter().cloned().fold(f64::INFINITY, f64::min);
    println!(
        "mibz2_open_1t_full,thread_cpu,{:.2},{:.2},{:.2},0,{:.2},{:.2},0,{},1T decode_with::<OpenCells> (admitted={} refused={} lanes={} fb={}; construct/walk=min-wall)",
        open_full_cpu, min_v, max_v, c_min, w_min, open_store_bytes,
        last_st.construct_admitted, last_st.construct_refused, last_st.walk_lanes, last_st.walk_fallback
    );

    // 3. Scan-only (Huffman + headers), thread CPU time
    let mut pre_blocks = Vec::new();
    {
        let mut sc = Scanner::new(SliceSource(&bz2));
        let mut syms = Vec::new();
        while let Event::Block { symbols, .. } = sc.next(syms).unwrap() {
            pre_blocks.push(symbols);
            syms = Vec::new();
        }
    }
    let mut scan_ts = Vec::with_capacity(rounds + 1);
    for _ in 0..=rounds {
        let t0 = thread_cpu_ns();
        let mut sc = Scanner::new(SliceSource(&bz2));
        let mut syms = Vec::new();
        let mut nblk = 0usize;
        while let Event::Block { symbols, .. } = sc.next(syms).unwrap() {
            nblk += 1;
            syms = symbols.syms;
        }
        assert_eq!(nblk, pre_blocks.len());
        scan_ts.push((thread_cpu_ns() - t0) as f64 / 1e6);
    }
    let scan_med = median(scan_ts[1..].to_vec());
    let scan_min = scan_ts[1..].iter().cloned().fold(f64::INFINITY, f64::min);
    let scan_max = scan_ts[1..]
        .iter()
        .cloned()
        .fold(f64::NEG_INFINITY, f64::max);
    println!(
        "mibz2_open_1t_scan_only,thread_cpu,{:.2},{:.2},{:.2},{:.2},0,0,0,0,Scanner::next (Huffman+headers, {} blocks)",
        scan_med, scan_min, scan_max, scan_med, pre_blocks.len()
    );

    // 4. Isolated MTF/RLE2 runs front (mibz2::runs::front_avx2 / mtf), thread CPU time
    let mut mtf_ts = Vec::with_capacity(rounds + 1);
    for _ in 0..=rounds {
        let t0 = thread_cpu_ns();
        let mut runs_buf = mibz2::runs::Runs::default();
        let mut total_n = 0usize;
        for sym in &pre_blocks {
            let n = mibz2::runs::front(sym, &mut runs_buf, k).unwrap();
            total_n += n;
        }
        std::hint::black_box(total_n);
        mtf_ts.push((thread_cpu_ns() - t0) as f64 / 1e6);
    }
    let mtf_med = median(mtf_ts[1..].to_vec());
    let mtf_min = mtf_ts[1..].iter().cloned().fold(f64::INFINITY, f64::min);
    let mtf_max = mtf_ts[1..]
        .iter()
        .cloned()
        .fold(f64::NEG_INFINITY, f64::max);
    println!(
        "mibz2_open_1t_mtf_runs_only,thread_cpu,{:.2},{:.2},{:.2},0,0,0,0,0,runs::mtf_runs (AVX2 MTF/RLE2 -> runs)",
        mtf_med, mtf_min, mtf_max
    );

    // 5. Isolated production AVX2 RLE1 + PCLMUL CRC + fold on the exact pre-RLE1 blocks
    let mut pre_rle_blocks: Vec<(Vec<u8>, u32)> = Vec::with_capacity(pre_blocks.len());
    {
        let mut ll = Vec::new();
        let mut counts = [0u32; 256];
        let mut tt = bwt::TVector::new();
        let mut seg = bwt::SegScratch::default();
        for sym in &pre_blocks {
            mibz2::mtf::mtf(sym, &mut ll, &mut counts, k).unwrap();
            bwt::build(&ll, &counts, &mut tt);
            let mut walked = Vec::new();
            bwt::walk_segments_room(&mut tt, sym.orig_ptr, &mut walked, &mut seg);
            pre_rle_blocks.push((walked, sym.crc));
        }
    }
    let mut rle_ts = Vec::with_capacity(rounds + 1);
    for _ in 0..=rounds {
        let t0 = thread_cpu_ns();
        let mut blk_out = Vec::with_capacity(1 << 20);
        let mut total_fold = 0u64;
        for (pre, expected_crc) in &pre_rle_blocks {
            blk_out.clear();
            rle::unrle(pre, &mut blk_out, k).unwrap();
            let c = crc::crc32(&blk_out, k);
            assert_eq!(c, *expected_crc);
            total_fold = total_fold.wrapping_add(fold_words(&blk_out));
        }
        std::hint::black_box(total_fold);
        rle_ts.push((thread_cpu_ns() - t0) as f64 / 1e6);
    }
    drop(pre_rle_blocks);
    drop(pre_blocks);
    let rle_med = median(rle_ts[1..].to_vec());
    let rle_min = rle_ts[1..].iter().cloned().fold(f64::INFINITY, f64::min);
    let rle_max = rle_ts[1..]
        .iter()
        .cloned()
        .fold(f64::NEG_INFINITY, f64::max);
    println!(
        "mibz2_open_1t_rle_crc_only,thread_cpu,{:.2},{:.2},{:.2},0,0,0,{:.2},0,AVX2 RLE1 + PCLMUL CRC + fold only",
        rle_med, rle_min, rle_max, rle_med
    );

    // 6. Derived apples-to-apples 1T Open stages (all thread_cpu):
    //    post_entropy = open_full_cpu - scan_med - mtf_med  (construct + walk + RLE1 + CRC + deliver)
    //    eval_only    = w_min + rle_med                     (walk + RLE1 + CRC + deliver)
    let post_mtf_cpu = (open_full_cpu - scan_med - mtf_med).max(0.0);
    let eval_only_est = w_min + rle_med;
    println!(
        "mibz2_open_1t_post_mtf_cpu,thread_cpu,{:.2},{:.2},{:.2},0,{:.2},{:.2},{:.2},{},Open1T full minus Scan minus MTF (apples-to-apples with two-stack Real)",
        post_mtf_cpu, post_mtf_cpu, post_mtf_cpu, c_min, w_min, rle_med, open_store_bytes
    );
    println!(
        "mibz2_open_1t_eval_only_est,thread_cpu,{:.2},{:.2},{:.2},0,0,{:.2},{:.2},{},Open1T walk(min-wall) + AVX2_RLE1 + PCLMUL_CRC (apples-to-apples with two-stack Supplied)",
        eval_only_est, eval_only_est, eval_only_est, w_min, rle_med, open_store_bytes
    );

    // 7. 2T decode_parallel(2) wall-clock context
    reset_all_real();
    let (med2, min2, max2) = time_rounds_wall(
        "decode_par2_all_real",
        rounds,
        &expected,
        expected_fold,
        || decode_parallel(&bz2, 2).unwrap(),
    );
    println!(
        "mibz2_decode_par2_all_real,wall,{:.2},{:.2},{:.2},0,0,0,0,0,decode_parallel(2) wall time (2-vCPU context)",
        med2, min2, max2
    );
}
