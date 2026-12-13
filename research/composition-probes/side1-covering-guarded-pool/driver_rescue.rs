//! Amendment 1 Rescue Driver: Factorial Separation of Guarded-32 (`Flat-G32`),
//! Zero-Copy Side-1 Equality (`Side1-Eq-G32`), and Fixed Monotone-Stack Covering (`Side1-CoverFix*`).
//! `#![forbid(unsafe_code)]`, links against the isolated scratch-overlay `mibz2`.

#![forbid(unsafe_code)]

use mibz2::{
    bwt::OpenCells,
    decode_block,
    open::side1_control,
    stream::{Event, Scanner, SliceSource},
    BzReader, Kernels, Scratch,
};
use std::{
    io::{BufRead, Cursor},
    sync::Arc,
    time::Instant,
};

const EXPECTED_BYTES_X4: usize = 838_800_784;
const EXPECTED_FOLD_X4: u64 = 2_207_528_678_264_994_632;
const EXPECTED_OPEN_CALLS_X4: u64 = 932;

const ARMS: &[(&str, u8, bool)] = &[
    ("Stock", 0, false),
    ("Flat-Lanes", 1, false),
    ("Flat-G32-Lanes", 5, false),
    ("Side1-Eq-G32-Lanes", 6, false),
    ("Side1-CoverFix-Lanes", 7, false),
    ("Flat-Tour", 1, true),
    ("Flat-G32-Tour", 5, true),
    ("Side1-Eq-G32-Tour", 6, true),
    ("Side1-CoverFix-G32-Tour", 8, true),
];

#[derive(Clone)]
struct Source(Arc<Vec<u8>>);
impl AsRef<[u8]> for Source {
    fn as_ref(&self) -> &[u8] {
        self.0.as_slice()
    }
}

#[derive(Default)]
struct Delivery {
    bytes: usize,
    blocks: usize,
    sum: u64,
}

impl Delivery {
    #[inline(never)]
    fn feed(&mut self, x: &[u8], check: Option<&[u8]>) {
        let bytes = std::hint::black_box(x);
        if let Some(raw) = check {
            let start = self.bytes % raw.len();
            assert!(
                bytes == &raw[start..start + bytes.len()],
                "byte mismatch at offset {}",
                self.bytes
            );
        }
        self.blocks += 1;
        self.bytes += bytes.len();
        let mut words = bytes.chunks_exact(8);
        let mut sum = self.sum;
        for w in &mut words {
            sum = sum.wrapping_add(u64::from_le_bytes(w.try_into().unwrap()));
        }
        for &b in words.remainder() {
            sum = sum.wrapping_add(u64::from(b));
        }
        self.sum = sum;
    }
}

fn thread_cpu_ns() -> u64 {
    let Ok(s) = std::fs::read_to_string("/proc/thread-self/schedstat") else {
        return 0;
    };
    s.split_whitespace()
        .next()
        .and_then(|x| x.parse::<u64>().ok())
        .unwrap_or(0)
}

fn read_proc_cpu_ms() -> f64 {
    let Ok(s) = std::fs::read_to_string("/proc/self/stat") else {
        return 0.0;
    };
    let Some(idx) = s.rfind(')') else {
        return 0.0;
    };
    let fields: Vec<&str> = s[idx + 2..].split_whitespace().collect();
    let utime: u64 = fields.get(11).and_then(|x| x.parse().ok()).unwrap_or(0);
    let stime: u64 = fields.get(12).and_then(|x| x.parse().ok()).unwrap_or(0);
    (utime + stime) as f64 * 10.0
}

fn vm_hwm_kib() -> u64 {
    let Ok(s) = std::fs::read_to_string("/proc/self/status") else {
        return 0;
    };
    for line in s.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            return rest
                .split_whitespace()
                .next()
                .and_then(|x| x.parse::<u64>().ok())
                .unwrap_or(0);
        }
    }
    0
}

fn run_seq(data: Source, check: Option<&[u8]>) -> (Delivery, u64) {
    let k = Kernels::detect();
    let mut scan = Scanner::new(SliceSource(data.as_ref()));
    let mut worker = Scratch::<OpenCells>::default();
    let mut syms = Vec::new();
    let mut out = Vec::new();
    let mut d = Delivery::default();
    #[cfg(diag)]
    let mut scan_ns = 0u64;
    #[cfg(not(diag))]
    let scan_ns = 0u64;
    loop {
        #[cfg(diag)]
        let t0 = Instant::now();
        let ev = scan.next(syms).expect("scan next");
        #[cfg(diag)]
        {
            scan_ns += t0.elapsed().as_nanos() as u64;
        }
        let Event::Block { symbols, .. } = ev else {
            break;
        };
        out.clear();
        decode_block(&symbols, k, &mut worker, &mut out).expect("decode_block");
        d.feed(&out, check);
        syms = symbols.syms;
    }
    (d, scan_ns)
}

fn run_bz_w2(data: Source, check: Option<&[u8]>) -> Delivery {
    let k = Kernels::detect();
    let mut rdr = BzReader::parallel_workers(
        Cursor::new(data),
        2,
        2 * mibz2::parallel::SLOTS_PER_THREAD,
        k,
        true,
    );
    let mut d = Delivery::default();
    loop {
        let x = rdr.fill_buf().expect("bz_w2 fill_buf");
        if x.is_empty() {
            break;
        }
        d.feed(x, check);
        let n = x.len();
        rdr.consume(n);
    }
    d
}

fn decode_open_result(data: &[u8]) -> Result<Vec<u8>, String> {
    let k = Kernels::detect();
    let mut scan = Scanner::new(SliceSource(data));
    let mut worker = Scratch::<OpenCells>::default();
    let mut syms = Vec::new();
    let mut out = Vec::new();
    let mut acc = Vec::new();
    loop {
        let ev = scan.next(syms).map_err(|e| format!("{e:?}"))?;
        let Event::Block { symbols, .. } = ev else {
            break;
        };
        out.clear();
        decode_block(&symbols, k, &mut worker, &mut out).map_err(|e| format!("{e:?}"))?;
        acc.extend_from_slice(&out);
        syms = symbols.syms;
    }
    Ok(acc)
}

fn test_adversarial_and_overflow(data_x1: &[u8], edge_dir: Option<&str>) {
    // 1. 40 corrupted / truncated streams against Stock
    let mut rng: u64 = 0x1234_5678_9ABC_DEF0;
    let mut next_u64 = || {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        rng
    };
    let slice_len = data_x1.len().min(512 * 1024);
    let mut open_hits = 0u64;
    for trial in 0..40 {
        let mut bad = data_x1[..slice_len].to_vec();
        if trial < 10 {
            bad.truncate(10 + (next_u64() as usize % (slice_len - 20)));
        } else {
            let pos = 10 + (next_u64() as usize % (slice_len - 10));
            bad[pos] ^= 1u8 << (next_u64() % 8);
        }
        side1_control::configure(0, false);
        let stock_res = decode_open_result(&bad);
        open_hits += side1_control::summary_stats()[0];
        for &(name, mode, tour) in &ARMS[1..] {
            side1_control::configure(mode, tour);
            let arm_res = decode_open_result(&bad);
            assert_eq!(
                arm_res, stock_res,
                "corrupted trial {trial} mismatch on arm {name}"
            );
        }
    }
    eprintln!("adversarial_corrupted_40=PASS open_hits={open_hits}");

    // 2. Forced Flat tape overflow fallback (set_flat_cap(4096) on first 512 KiB of wikidata)
    let first_stream = {
        let k = Kernels::detect();
        let mut scan = Scanner::new(SliceSource(data_x1));
        let mut worker = Scratch::<OpenCells>::default();
        let mut out = Vec::new();
        let mut blocks = Vec::new();
        for _ in 0..12 {
            let Event::Block { symbols, .. } = scan.next(Vec::new()).unwrap() else {
                break;
            };
            out.clear();
            decode_block(&symbols, k, &mut worker, &mut out).unwrap();
            blocks.push((symbols, out.clone()));
        }
        blocks
    };
    let k = Kernels::detect();
    for &(name, mode, tour) in &ARMS[1..] {
        side1_control::configure(mode, tour);
        side1_control::set_flat_cap(4096);
        let mut worker = Scratch::<OpenCells>::default();
        let mut out = Vec::new();
        for (syms, expected) in &first_stream {
            out.clear();
            decode_block(syms, k, &mut worker, &mut out).expect("overflow fallback decode");
            assert_eq!(&out, expected, "overflow fallback mismatch on {name}");
        }
        let st = side1_control::summary_stats();
        assert!(
            st[1] > 0,
            "expected at least one forced flat overflow on {name}, got 0"
        );
    }
    eprintln!("forced_flat_overflow_fallback=PASS arms={}", ARMS.len() - 1);

    // 3. Synthetic boundary / RLE1 / periodic / SLAB-crossing streams staged by Python bz2
    if let Some(dir) = edge_dir {
        let mut entries: Vec<_> = std::fs::read_dir(dir)
            .expect("read edge_dir")
            .filter_map(|e| e.ok())
            .filter(|e| e.path().extension().and_then(|s| s.to_str()) == Some("bz2"))
            .collect();
        entries.sort_by_key(|e| e.file_name());
        let mut checked = 0usize;
        let mut total_open = 0u64;
        for e in entries {
            let p = e.path();
            let bz = std::fs::read(&p).unwrap();
            let raw_path = p.with_extension("raw");
            let expected_raw = raw_path.exists().then(|| std::fs::read(&raw_path).unwrap());
            side1_control::configure(0, false);
            let stock_res = decode_open_result(&bz);
            if let Some(ref raw) = expected_raw {
                assert_eq!(
                    stock_res.as_ref().expect("valid edge stream"),
                    raw,
                    "stock vs python bz2 mismatch on {:?}",
                    p.file_name()
                );
            }
            for &(name, mode, tour) in &ARMS[1..] {
                side1_control::configure(mode, tour);
                let arm_res = decode_open_result(&bz);
                assert_eq!(
                    arm_res, stock_res,
                    "edge case {:?} mismatch on arm {name}",
                    p.file_name()
                );
                total_open += side1_control::summary_stats()[0];
            }
            checked += 1;
        }
        eprintln!("synthetic_edge_suite=PASS cases={checked} open_hits={total_open}");
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let mode_cmd = args.get(1).map(|s| s.as_str()).unwrap_or("verify");
    let bz2_path = &args[2];
    let data_x1 = std::fs::read(bz2_path).expect("read wikidata.bz2");
    let mut data_x4_vec = Vec::with_capacity(data_x1.len() * 4);
    for _ in 0..4 {
        data_x4_vec.extend_from_slice(&data_x1);
    }
    let data_x4 = Source(Arc::new(data_x4_vec));

    match mode_cmd {
        "verify" => {
            let edge_dir = args.get(3).map(|s| s.as_str());
            side1_control::configure(0, false);
            let ref_x1 = mibz2::decode(&data_x1).expect("stock decode");
            assert_eq!(ref_x1.len(), 209_700_196);
            test_adversarial_and_overflow(&data_x1, edge_dir);
            for &(name, m, tour) in ARMS {
                side1_control::configure(m, tour);
                let (d1, _) = run_seq(data_x4.clone(), Some(&ref_x1));
                let st1 = side1_control::summary_stats();
                assert_eq!(d1.bytes, EXPECTED_BYTES_X4);
                assert_eq!(d1.sum, EXPECTED_FOLD_X4, "seq fold mismatch on {name}");
                assert_eq!(
                    st1[0], EXPECTED_OPEN_CALLS_X4,
                    "seq open_calls mismatch on {name}"
                );
                assert_eq!(st1[1], 0, "unexpected flat overflow on {name}");

                side1_control::configure(m, tour);
                let d2 = run_bz_w2(data_x4.clone(), Some(&ref_x1));
                let st2 = side1_control::summary_stats();
                assert_eq!(d2.bytes, EXPECTED_BYTES_X4);
                assert_eq!(d2.sum, EXPECTED_FOLD_X4, "bz_w2 fold mismatch on {name}");
                assert_eq!(
                    st2[0], EXPECTED_OPEN_CALLS_X4,
                    "bz_w2 open_calls mismatch on {name}"
                );
                println!(
                    "VERIFY\t{name}\topen_calls={}\toverflows={}\ttours={}\tlanes={}\tfallback={}\tfold={}",
                    st1[0], st1[1], st1[2], st1[3], st1[4], d1.sum
                );
            }
        }
        "diag" => {
            println!("round\tarm\tcpu_ms\twall_ms\tscan_ms\tpass1_ms\tinduce_ms\twire_ms\twalk_ms\tother_ms\tmax_codes\tmean_codes\tmax_pool_B\tmean_pool_B\topen_calls\ttours\tlanes");
            for r in 1..=3 {
                for &(name, m, tour) in ARMS {
                    side1_control::configure(m, tour);
                    let c0 = thread_cpu_ns();
                    let t0 = Instant::now();
                    let (d, scan_ns) = run_seq(data_x4.clone(), None);
                    let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
                    let cpu_ms = thread_cpu_ns().saturating_sub(c0) as f64 / 1e6;
                    assert_eq!(d.bytes, EXPECTED_BYTES_X4);
                    assert_eq!(d.sum, EXPECTED_FOLD_X4);
                    let st = side1_control::summary_stats();
                    assert_eq!(st[0], EXPECTED_OPEN_CALLS_X4);
                    let calls = st[0].max(1);
                    let scan_ms = scan_ns as f64 / 1e6;
                    let construct_ms = st[5] as f64 / 1e6;
                    let induce_ms = st[6] as f64 / 1e6;
                    let wire_ms = st[7] as f64 / 1e6;
                    let pass1_ms = (construct_ms - induce_ms - wire_ms).max(0.0);
                    let walk_ms = st[8] as f64 / 1e6;
                    let other_ms = (wall_ms - scan_ms - construct_ms - walk_ms).max(0.0);
                    println!(
                        "{r}\t{name}\t{cpu_ms:.3}\t{wall_ms:.3}\t{scan_ms:.3}\t{pass1_ms:.3}\t{induce_ms:.3}\t{wire_ms:.3}\t{walk_ms:.3}\t{other_ms:.3}\t{}\t{:.1}\t{}\t{:.1}\t{}\t{}\t{}",
                        st[9],
                        st[10] as f64 / calls as f64,
                        st[11],
                        st[12] as f64 / calls as f64,
                        st[0],
                        st[2],
                        st[3]
                    );
                }
            }
        }
        "bench-one" => {
            let route = args[3].as_str();
            let arm_idx: usize = args[4].parse().unwrap();
            let round: usize = args[5].parse().unwrap();
            let (name, m, tour) = ARMS[arm_idx];
            side1_control::configure(m, tour);
            let dw = if route == "seq" {
                run_seq(data_x4.clone(), None).0
            } else {
                run_bz_w2(data_x4.clone(), None)
            };
            assert_eq!(dw.bytes, EXPECTED_BYTES_X4);
            assert_eq!(dw.sum, EXPECTED_FOLD_X4);

            let cpu0 = if route == "seq" {
                thread_cpu_ns() as f64 / 1e6
            } else {
                read_proc_cpu_ms()
            };
            let t0 = Instant::now();
            side1_control::configure(m, tour);
            let d = if route == "seq" {
                run_seq(data_x4.clone(), None).0
            } else {
                run_bz_w2(data_x4.clone(), None)
            };
            let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
            let cpu1 = if route == "seq" {
                thread_cpu_ns() as f64 / 1e6
            } else {
                read_proc_cpu_ms()
            };
            let cpu_ms = (cpu1 - cpu0).max(0.0);
            assert_eq!(d.bytes, EXPECTED_BYTES_X4);
            assert_eq!(d.sum, EXPECTED_FOLD_X4);
            let hwm = vm_hwm_kib();
            let st = side1_control::summary_stats();
            assert_eq!(st[0], EXPECTED_OPEN_CALLS_X4);
            println!(
                "{round}\t{route}\t{name}\t{cpu_ms:.3}\t{wall_ms:.3}\t{hwm}\t{}\t{}\t{}\t{}",
                d.sum, st[0], st[2], st[3]
            );
        }
        _ => panic!("unknown command {mode_cmd}"),
    }
}
