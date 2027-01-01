use mibz2::bwt::{InverseBwt, OpenCells};
use mibz2::crc;
use mibz2::mtf;
use mibz2::rle;
use mibz2::runs;
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{BzReader, Kernels};
use std::io::Read;
use std::path::Path;
use std::time::Instant;

#[repr(C)]
#[derive(Default)]
struct Rusage {
    ru_utime: Timeval,
    ru_stime: Timeval,
    ru_maxrss: i64,
    ru_ixrss: i64,
    ru_idrss: i64,
    ru_isrss: i64,
    ru_minflt: i64,
    ru_majflt: i64,
    ru_nswap: i64,
    ru_inblock: i64,
    ru_oublock: i64,
    ru_msgsnd: i64,
    ru_msgrcv: i64,
    ru_nsignals: i64,
    ru_nvcsw: i64,
    ru_nivcsw: i64,
}

#[repr(C)]
#[derive(Default)]
struct Timeval {
    tv_sec: i64,
    tv_usec: i64,
}

extern "C" {
    fn getrusage(who: i32, usage: *mut Rusage) -> i32;
}

fn rusage() -> Rusage {
    let mut r = Rusage::default();
    unsafe {
        let _ = getrusage(0, &mut r);
    }
    r
}

fn time_fn<T>(f: impl FnOnce() -> T) -> (T, f64, i64) {
    let r0 = rusage();
    let t0 = Instant::now();
    let v = f();
    let dt = t0.elapsed().as_secs_f64() * 1000.0;
    let r1 = rusage();
    (v, dt, r1.ru_minflt - r0.ru_minflt)
}

fn ms_between(a: &Timeval, b: &Timeval) -> f64 {
    ((b.tv_sec - a.tv_sec) as f64) * 1000.0 + ((b.tv_usec - a.tv_usec) as f64) / 1000.0
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("usage: high-exp-diag FILE...");
        std::process::exit(1);
    }
    let k = Kernels::detect();
    println!(
        "{:<18} {:>7} {:>9} {:>5} {:>6} {:>7} {:>7} {:>7} {:>7} {:>7} {:>7} {:>7} {:>7} {:>8} {:>8} {:>6}",
        "corpus",
        "in_kb",
        "out_kb",
        "blks",
        "exp",
        "scan",
        "front",
        "invert",
        "unrle",
        "un_pre",
        "un_reu",
        "crc",
        "sum1t",
        "dec1t",
        "par1_w",
        "flt_un"
    );
    for arg in &args {
        let path = Path::new(arg);
        let name = path.file_stem().unwrap().to_string_lossy().to_string();
        let data = std::fs::read(path).expect("read");

        let mut sc = Scanner::new(SliceSource(&data));
        let mut syms = Vec::new();
        let mut bwt_k = OpenCells::default();
        let mut runs_buf = runs::Runs::default();
        let mut ll = Vec::new();
        let mut counts = [0u32; 256];

        let mut n_blocks = 0usize;
        let mut total_bwt_rows = 0usize;
        let mut total_out = 0usize;
        let mut scan_ms = 0.0;
        let mut front_ms = 0.0;
        let mut invert_ms = 0.0;
        let mut unrle_ms = 0.0;
        let mut unrle_flt = 0i64;
        let mut unrle_pre_ms = 0.0;
        let mut unrle_reu_ms = 0.0;
        let mut crc_ms = 0.0;
        let mut run_cnt = 0usize;
        let mut merge_cnt = 0usize;
        let mut reused_out = Vec::new();

        loop {
            let (ev, dt, _) = time_fn(|| sc.next(std::mem::take(&mut syms)));
            scan_ms += dt;
            match ev.expect("scan") {
                Event::Done => break,
                Event::Block { symbols, .. } => {
                    n_blocks += 1;
                    let n_rows = if bwt_k.reads_runs() && runs::takes_runs(&symbols) {
                        let (n, dt, _) = time_fn(|| runs::front(&symbols, &mut runs_buf, k).unwrap());
                        front_ms += dt;
                        let (ok, dt, _) =
                            time_fn(|| bwt_k.invert_runs(&runs_buf, n, symbols.orig_ptr, &mut ll, k));
                        invert_ms += dt;
                        assert!(ok);
                        n
                    } else {
                        let (n, dt, _) =
                            time_fn(|| mtf::mtf(&symbols, &mut ll, &mut counts, k).unwrap());
                        front_ms += dt;
                        let (_, dt, _) = time_fn(|| {
                            bwt_k.invert_in_place(&mut ll, &counts, symbols.orig_ptr);
                        });
                        invert_ms += dt;
                        n
                    };
                    syms = symbols.syms;
                    total_bwt_rows += n_rows;

                    // Measure fresh unrle (exact Vec growth as finish() does)
                    let mut fresh = Vec::new();
                    let (r, dt, flt) = time_fn(|| rle::unrle(&ll, &mut fresh, k));
                    r.unwrap();
                    unrle_ms += dt;
                    unrle_flt += flt;
                    let out_len = fresh.len();
                    total_out += out_len;

                    // Measure CRC over expanded buffer
                    let (c, dt, _) = time_fn(|| crc::crc32(&fresh, k));
                    crc_ms += dt;
                    assert_eq!(c, symbols.crc);

                    // Measure exact-presized fresh unrle
                    let mut pre = Vec::with_capacity(out_len);
                    let (r, dt, _) = time_fn(|| rle::unrle(&ll, &mut pre, k));
                    r.unwrap();
                    unrle_pre_ms += dt;

                    // Measure warm/reused unrle
                    reused_out.clear();
                    reused_out.reserve(out_len);
                    let (r, dt, _) = time_fn(|| rle::unrle(&ll, &mut reused_out, k));
                    r.unwrap();
                    unrle_reu_ms += dt;

                    // Count RLE1 runs and consecutive same-byte merges
                    let mut i = 0usize;
                    let mut prev_c: Option<u8> = None;
                    let mut prev_end = usize::MAX;
                    while i + 3 < ll.len() {
                        let ch = ll[i];
                        if ll[i + 1] == ch && ll[i + 2] == ch && ll[i + 3] == ch {
                            run_cnt += 1;
                            if prev_c == Some(ch) && prev_end == i {
                                merge_cnt += 1;
                            }
                            prev_c = Some(ch);
                            prev_end = i + 5;
                            i += 5;
                        } else {
                            i += 1;
                        }
                    }
                }
            }
        }

        let sum = scan_ms + front_ms + invert_ms + unrle_ms + crc_ms;

        // Time fresh public APIs (median of 5)
        let mut dec1 = Vec::new();
        let mut par1 = Vec::new();
        let mut rdr1 = Vec::new();
        let mut rdr4 = Vec::new();
        let mut buf = vec![0u8; 4 << 20];
        for _ in 0..5 {
            let (out, dt, _) = time_fn(|| mibz2::decode(&data).unwrap());
            assert_eq!(out.len(), total_out);
            dec1.push(dt);
            let (out, dt, _) = time_fn(|| mibz2::decode_parallel(&data, 1).unwrap());
            assert_eq!(out.len(), total_out);
            par1.push(dt);
            let (_, dt, _) = time_fn(|| {
                let mut r = BzReader::new(std::io::Cursor::new(&data));
                let mut n = 0usize;
                loop {
                    let k = r.read(&mut buf).unwrap();
                    if k == 0 {
                        break;
                    }
                    n += k;
                }
                assert_eq!(n, total_out);
            });
            rdr1.push(dt);
            let (_, dt, _) = time_fn(|| {
                let mut r = BzReader::parallel(std::io::Cursor::new(data.clone()), 4);
                let mut n = 0usize;
                loop {
                    let k = r.read(&mut buf).unwrap();
                    if k == 0 {
                        break;
                    }
                    n += k;
                }
                assert_eq!(n, total_out);
            });
            rdr4.push(dt);
        }
        for v in [&mut dec1, &mut par1, &mut rdr1, &mut rdr4] {
            v.sort_by(|a, b| a.total_cmp(b));
        }

        let exp = if total_bwt_rows > 0 {
            total_out as f64 / total_bwt_rows as f64
        } else {
            0.0
        };
        println!(
            "{:<18} {:>7.1} {:>9.1} {:>5} {:>6.2} {:>7.3} {:>7.3} {:>7.3} {:>7.3} {:>7.3} {:>7.3} {:>7.3} {:>7.3} {:>8.3} {:>8.3} {:>6} | rdr1={:.3} rdr4={:.3} runs={} merges={}",
            name,
            data.len() as f64 / 1024.0,
            total_out as f64 / 1024.0,
            n_blocks,
            exp,
            scan_ms,
            front_ms,
            invert_ms,
            unrle_ms,
            unrle_pre_ms,
            unrle_reu_ms,
            crc_ms,
            sum,
            dec1[2],
            par1[2],
            unrle_flt,
            rdr1[2],
            rdr4[2],
            run_cnt,
            merge_cnt,
        );
    }
    let _ = ms_between;
}
