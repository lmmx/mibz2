#![forbid(unsafe_code)]
//! Benchmark & exactness driver for `kraft-jump-scout-certificates`.
//!
//! Subcommands:
//!   verify <name=path>...
//!   discover [--repeats N] <name=path>...
//!   single --arm <BZ|BZ2|PL|JS_RawH|JS_Pull|JS_Stream> --workers <W> --file <path> [--warmup]

use kraft_jump_scout_certificates::adversarial::{
    build_early_eob_adversarial_stream, build_false_magic_stream, build_malformed_cases,
    build_multistream_mixed,
};
use kraft_jump_scout_certificates::cert::{
    parse_block_header, read_stream_header, JumpScout, ParsedHeader, ScoutOutput,
};
use kraft_jump_scout_certificates::decoder::{
    decode_js_slice, decode_js_stream, DecodeTelemetry, JsConfig,
};
use kraft_jump_scout_certificates::finder::find_all_magics_f4;
use kraft_jump_scout_certificates::stats::{
    process_stat_counters, process_vm_hwm_kib, thread_schedstat, ByteFolder, StreamHasher,
};
use mibz2::pooled::decode_pooled_into;
use mibz2::{BzReader, Kernels};
use std::fs;
use std::io::{BufRead, Cursor};
use std::time::Instant;

fn run_bz_file(path: &str, workers: usize, slots: usize) -> (u64, u64, u64, u64) {
    let (m0_e, m0_d, _) = thread_schedstat();
    let fh = fs::File::open(path).expect("open file for BzReader");
    let mut r = BzReader::parallel_workers(fh, workers, slots, Kernels::detect(), true);
    let mut folder = ByteFolder::default();
    loop {
        let buf = r.fill_buf().expect("BzReader fill_buf");
        if buf.is_empty() {
            break;
        }
        let n = buf.len();
        folder.update(buf);
        r.consume(n);
    }
    let (fold, len) = folder.finish();
    let (m1_e, m1_d, _) = thread_schedstat();
    (
        fold,
        len,
        m1_e.saturating_sub(m0_e),
        m1_d.saturating_sub(m0_d),
    )
}

fn run_bz_hash(data: &[u8], workers: usize, slots: usize) -> (u64, u64, u64) {
    let mut r = BzReader::parallel_workers(Cursor::new(data.to_vec()), workers, slots, Kernels::detect(), true);
    let mut h = StreamHasher::default();
    loop {
        let buf = r.fill_buf().expect("BzReader fill_buf");
        if buf.is_empty() {
            break;
        }
        let n = buf.len();
        h.update(buf);
        r.consume(n);
    }
    h.finish()
}

fn run_pl(data: &[u8], workers: usize) -> (u64, u64, u64, u64) {
    let (m0_e, m0_d, _) = thread_schedstat();
    let mut folder = ByteFolder::default();
    // Note: decode_pooled_into(data, threads) spawns `threads - 1` workers beside caller; pass `workers + 1`
    // so PL runs `workers` workers beside the calling thread (matching BZ and JS_Pull worker count!).
    decode_pooled_into(data, workers + 1, |b| folder.update(b)).expect("decode_pooled_into");
    let (fold, len) = folder.finish();
    let (m1_e, m1_d, _) = thread_schedstat();
    (
        fold,
        len,
        m1_e.saturating_sub(m0_e),
        m1_d.saturating_sub(m0_d),
    )
}

fn run_pl_hash(data: &[u8], workers: usize) -> (u64, u64, u64) {
    let mut h = StreamHasher::default();
    decode_pooled_into(data, workers + 1, |b| h.update(b)).expect("decode_pooled_into");
    h.finish()
}

fn cmd_verify(args: &[String]) {
    println!("corpus\tarm\tworkers\tbytes\tfold\tfnv\tblocks\tprobe_pct\thandover_kb\trollbacks\tstatus");
    let mut corpora: Vec<(String, Vec<u8>)> = Vec::new();
    for a in args {
        let (name, path) = a.split_once('=').expect("expected name=path");
        corpora.push((name.to_string(), fs::read(path).expect("read corpus")));
    }
    corpora.push(("adv_false_magic".to_string(), build_false_magic_stream()));
    corpora.push(("adv_early_eob".to_string(), build_early_eob_adversarial_stream()));
    corpora.push(("adv_multistream".to_string(), build_multistream_mixed()));

    for (name, data) in &corpora {
        // Ground truth via unmodified mibz2::decode.
        let truth_bytes = mibz2::decode(data).unwrap_or_else(|e| panic!("{name}: truth decode: {e:?}"));
        let mut th = StreamHasher::default();
        th.update(&truth_bytes);
        let (want_fold, want_len, want_fnv) = th.finish();
        drop(truth_bytes);

        for w in [1usize, 2, 4] {
            // BZ
            let (f, l, h) = run_bz_hash(data, w, 4 * w);
            assert_eq!((f, l, h), (want_fold, want_len, want_fnv), "{name} BZ w={w}");
            println!("{name}\tBZ\t{w}\t{l}\t{f}\t{h:016x}\t-\t-\t-\t-\tOK");

            // PL
            let (f, l, h) = run_pl_hash(data, w);
            assert_eq!((f, l, h), (want_fold, want_len, want_fnv), "{name} PL w={w}");
            println!("{name}\tPL\t{w}\t{l}\t{f}\t{h:016x}\t-\t-\t-\t-\tOK");

            // JS_RawH
            let mut sh = StreamHasher::default();
            let tel = decode_js_slice(data, JsConfig::js_raw_h(w), Kernels::detect(), |b| {
                sh.update(b)
            })
            .unwrap_or_else(|e| panic!("{name} JS_RawH w={w}: {e:?}"));
            let (f, l, h) = sh.finish();
            assert_eq!((f, l, h), (want_fold, want_len, want_fnv), "{name} JS_RawH w={w}");
            let pct = tel.scout.probe_bytes_scanned as f64 * 100.0 / data.len().max(1) as f64;
            println!(
                "{name}\tJS_RawH\t{w}\t{l}\t{f}\t{h:016x}\t{}\t{pct:.2}\t{:.1}\t{}\tOK",
                tel.blocks_decoded,
                tel.handover_bytes as f64 / 1024.0,
                tel.rollbacks
            );

            // JS_Pull
            let mut sh = StreamHasher::default();
            let tel = decode_js_slice(data, JsConfig::js_pull(w), Kernels::detect(), |b| {
                sh.update(b)
            })
            .unwrap_or_else(|e| panic!("{name} JS_Pull w={w}: {e:?}"));
            let (f, l, h) = sh.finish();
            assert_eq!((f, l, h), (want_fold, want_len, want_fnv), "{name} JS_Pull w={w}");
            let pct = tel.scout.probe_bytes_scanned as f64 * 100.0 / data.len().max(1) as f64;
            println!(
                "{name}\tJS_Pull\t{w}\t{l}\t{f}\t{h:016x}\t{}\t{pct:.2}\t{:.1}\t{}\tOK",
                tel.blocks_decoded,
                tel.handover_bytes as f64 / 1024.0,
                tel.rollbacks
            );

            // JS_Stream
            let mut sh = StreamHasher::default();
            let tel = decode_js_stream(
                Cursor::new(data.as_slice()),
                JsConfig::js_pull(w),
                Kernels::detect(),
                |b| sh.update(b),
            )
            .unwrap_or_else(|e| panic!("{name} JS_Stream w={w}: {e:?}"));
            let (f, l, h) = sh.finish();
            assert_eq!((f, l, h), (want_fold, want_len, want_fnv), "{name} JS_Stream w={w}");
            let pct = tel.scout.probe_bytes_scanned as f64 * 100.0 / data.len().max(1) as f64;
            println!(
                "{name}\tJS_Stream\t{w}\t{l}\t{f}\t{h:016x}\t{}\t{pct:.2}\t{:.1}\t{}\tOK",
                tel.blocks_decoded,
                tel.handover_bytes as f64 / 1024.0,
                tel.rollbacks
            );
        }
    }

    // Malformed-input parity matrix (18 cases)
    let mut mal_ok = 0usize;
    for (label, bytes) in build_malformed_cases() {
        let want = mibz2::decode_parallel(&bytes, 2).expect_err("expected mibz2 error");
        let got_pull = decode_js_slice(&bytes, JsConfig::js_pull(2), Kernels::detect(), |_| {})
            .expect_err("expected JS_Pull error");
        assert_eq!(got_pull, want, "malformed {label} JS_Pull");
        let got_raw = decode_js_slice(&bytes, JsConfig::js_raw_h(2), Kernels::detect(), |_| {})
            .expect_err("expected JS_RawH error");
        assert_eq!(got_raw, want, "malformed {label} JS_RawH");
        let got_stream = decode_js_stream(
            Cursor::new(bytes.as_slice()),
            JsConfig::js_pull(2),
            Kernels::detect(),
            |_| {},
        )
        .expect_err("expected JS_Stream error");
        assert_eq!(got_stream.kind, want.kind, "malformed {label} JS_Stream");
        mal_ok += 1;
    }
    eprintln!("VERIFY PASS: {} corpora x 3 worker counts x 5 arms + {mal_ok}/18 malformed cases 100% exact", corpora.len());
}

fn median_f64(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.total_cmp(b));
    v[v.len() / 2]
}

fn cmd_discover(args: &[String]) {
    let mut repeats = 7usize;
    let mut items: Vec<(String, Vec<u8>)> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--repeats" {
            repeats = args[i + 1].parse().expect("repeats");
            i += 2;
        } else {
            let (name, path) = args[i].split_once('=').expect("name=path");
            items.push((name.to_string(), fs::read(path).expect("read")));
            i += 1;
        }
    }
    items.push(("adv_false_magic".to_string(), build_false_magic_stream()));
    items.push(("adv_early_eob".to_string(), build_early_eob_adversarial_stream()));
    items.push(("adv_multistream".to_string(), build_multistream_mixed()));

    println!(
        "corpus\tcomp_bytes\tblocks\tlarge\trunts\tf4_bytes\tf4_lines\tf4_ms\tf4_gbs\tjs_raw_bytes\tjs_raw_pct\tjs_raw_ms\tjs_cal_bytes\tjs_cal_pct\tjs_cal_lines\tjs_cal_line_pct\tjs_cal_ms\thdr_only_ms\tnet_js_ms\tnet_vs_f4\tshell0_pct\tguard_fb\tprefilt\tlarge_p50_err_b\tlarge_p90_err_b\tlarge_max_rel_pct\tbz_syms_kb\tcert_kb\thandover_ratio"
    );

    for (name, data) in &items {
        // Ground-truth block spans & total symbol counts via mibz2::scan / read_item.
        let mut total_syms: u64 = 0;
        {
            let mut sc = mibz2::stream::Scanner::new(mibz2::stream::SliceSource(data));
            let mut syms = Vec::new();
            loop {
                match sc.next(syms).expect("scan ground truth") {
                    mibz2::stream::Event::Block { symbols, .. } => {
                        total_syms += symbols.syms.len() as u64;
                        syms = symbols.syms;
                    }
                    mibz2::stream::Event::Done => break,
                }
            }
        }

        // Exact block end bits via mibz2::scan!
        let spans: Vec<_> = mibz2::scan(data).map(|s| s.expect("scan")).collect();
        let n_blocks = spans.len();
        let mut large_abs_err_b: Vec<f64> = Vec::new();
        let mut large_rel_pct: Vec<f64> = Vec::new();
        let mut n_large = 0usize;
        let mut n_runts = 0usize;
        let mut total_cert_bytes: u64 = 0;

        for sp in &spans {
            if let Ok(ParsedHeader::Block(c)) = parse_block_header(data, sp.start_bit, sp.level) {
                total_cert_bytes += c.handover_bytes() as u64;
                if c.is_runt() {
                    n_runts += 1;
                } else {
                    n_large += 1;
                    let actual_pay = sp.end_bit.saturating_sub(c.payload_bit);
                    let err_bits = actual_pay.abs_diff(c.e_kraft_bits) as f64;
                    large_abs_err_b.push(err_bits / 8.0);
                    if actual_pay > 0 {
                        large_rel_pct.push(err_bits * 100.0 / actual_pay as f64);
                    }
                }
            }
        }
        large_abs_err_b.sort_by(|a, b| a.total_cmp(b));
        large_rel_pct.sort_by(|a, b| a.total_cmp(b));
        let p50_err = if large_abs_err_b.is_empty() {
            0.0
        } else {
            large_abs_err_b[large_abs_err_b.len() / 2]
        };
        let p90_err = if large_abs_err_b.is_empty() {
            0.0
        } else {
            large_abs_err_b[(large_abs_err_b.len() * 9) / 10]
        };
        let max_rel = large_rel_pct.last().copied().unwrap_or(0.0);

        // Helper to run full JumpScout walk across stream.
        let run_scout = |cal: bool, guard: bool| -> (u64, u64, u64, u64, u64, u64) {
            let mut scout = JumpScout::new(cal, guard);
            let Some(init_lvl) = read_stream_header(data, 0) else {
                return (0, 0, 0, 0, 0, 0);
            };
            let mut cur = Some((32u64, init_lvl));
            let mut guard_iters = 0usize;
            while let Some((bit, level)) = cur {
                guard_iters += 1;
                if guard_iters > n_blocks + 64 {
                    break;
                }
                match scout.scout_at(data, bit, level) {
                    ScoutOutput::Block { next_hit, .. } => {
                        cur = next_hit.map(|h| (h.bit, level));
                    }
                    ScoutOutput::StreamEnd { next_stream, .. } => {
                        cur = next_stream;
                    }
                    ScoutOutput::Error(_) => break,
                }
            }
            (
                scout.stats.probe_bytes_scanned,
                scout.stats.probe_cache_lines,
                scout.stats.first_shell_hits,
                scout.stats.guard_fallbacks,
                scout.stats.false_hits_prefiltered,
                scout.stats.blocks_scouted,
            )
        };

        // Measure D_F4, D_JS_Raw, D_JS_Cal, and Header-Only parse over `repeats` paired rounds!
        let mut f4_ms_v = Vec::with_capacity(repeats);
        let mut js_raw_ms_v = Vec::with_capacity(repeats);
        let mut js_cal_ms_v = Vec::with_capacity(repeats);
        let mut hdr_ms_v = Vec::with_capacity(repeats);
        let (mut f4_bytes, mut f4_lines) = (0usize, 0usize);
        let mut raw_stats = (0u64, 0u64, 0u64, 0u64, 0u64, 0u64);
        let mut cal_stats = (0u64, 0u64, 0u64, 0u64, 0u64, 0u64);

        for _ in 0..repeats {
            let t = Instant::now();
            let (hits, b, l) = find_all_magics_f4(data);
            std::hint::black_box(hits.len());
            f4_ms_v.push(t.elapsed().as_secs_f64() * 1000.0);
            f4_bytes = b;
            f4_lines = l;

            let t = Instant::now();
            raw_stats = run_scout(false, false);
            std::hint::black_box(raw_stats.0);
            js_raw_ms_v.push(t.elapsed().as_secs_f64() * 1000.0);

            let t = Instant::now();
            cal_stats = run_scout(true, true);
            std::hint::black_box(cal_stats.0);
            js_cal_ms_v.push(t.elapsed().as_secs_f64() * 1000.0);

            // Header-only parse on known spans (prices the header work JumpScout ALREADY saves workers!)
            let t = Instant::now();
            let mut acc = 0u64;
            for sp in &spans {
                if let Ok(ParsedHeader::Block(c)) = parse_block_header(data, sp.start_bit, sp.level)
                {
                    acc = acc.wrapping_add(c.payload_bit);
                }
            }
            std::hint::black_box(acc);
            hdr_ms_v.push(t.elapsed().as_secs_f64() * 1000.0);
        }

        let f4_ms = median_f64(&mut f4_ms_v);
        let js_raw_ms = median_f64(&mut js_raw_ms_v);
        let js_cal_ms = median_f64(&mut js_cal_ms_v);
        let hdr_ms = median_f64(&mut hdr_ms_v);
        let net_js_ms = (js_cal_ms - hdr_ms).max(0.0);
        let net_vs_f4 = if f4_ms > 0.0 { net_js_ms / f4_ms } else { 0.0 };
        let f4_gbs = (data.len() as f64 / 1e9) / (f4_ms / 1000.0).max(1e-9);
        let raw_pct = raw_stats.0 as f64 * 100.0 / data.len().max(1) as f64;
        let cal_pct = cal_stats.0 as f64 * 100.0 / data.len().max(1) as f64;
        let cal_line_pct = cal_stats.1 as f64 * 100.0 / f4_lines.max(1) as f64;
        let shell0_pct = cal_stats.2 as f64 * 100.0 / cal_stats.5.max(1) as f64;
        let bz_syms_kb = (total_syms * 2) as f64 / 1024.0;
        let cert_kb = total_cert_bytes as f64 / 1024.0;
        let ho_ratio = if bz_syms_kb > 0.0 {
            cert_kb / bz_syms_kb
        } else {
            0.0
        };

        println!(
            "{name}\t{}\t{n_blocks}\t{n_large}\t{n_runts}\t{f4_bytes}\t{f4_lines}\t{f4_ms:.3}\t{f4_gbs:.2}\t{}\t{raw_pct:.2}\t{js_raw_ms:.3}\t{}\t{cal_pct:.2}\t{}\t{cal_line_pct:.2}\t{js_cal_ms:.3}\t{hdr_ms:.3}\t{net_js_ms:.3}\t{net_vs_f4:.3}\t{shell0_pct:.1}\t{}\t{}\t{p50_err:.0}\t{p90_err:.0}\t{max_rel:.2}\t{bz_syms_kb:.1}\t{cert_kb:.1}\t{ho_ratio:.4}",
            data.len(),
            raw_stats.0,
            cal_stats.0,
            cal_stats.1,
            cal_stats.3,
            cal_stats.4,
        );
    }
}

fn cmd_single(args: &[String]) {
    let mut arm = String::new();
    let mut workers = 2usize;
    let mut file = String::new();
    let mut warmup = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--arm" => {
                arm = args[i + 1].clone();
                i += 2;
            }
            "--workers" => {
                workers = args[i + 1].parse().expect("workers");
                i += 2;
            }
            "--file" => {
                file = args[i + 1].clone();
                i += 2;
            }
            "--warmup" => {
                warmup = true;
                i += 1;
            }
            other => panic!("unknown arg {other}"),
        }
    }

    // For streaming arms (BZ, BZ2, JS_Stream), read directly from `File` so the compressed file
    // is NOT held whole in RAM!
    let data_opt: Option<Vec<u8>> = if matches!(arm.as_str(), "BZ" | "BZ2" | "JS_Stream") {
        None
    } else {
        Some(fs::read(&file).expect("read file"))
    };

    if warmup {
        match arm.as_str() {
            "BZ" => {
                let _ = run_bz_file(&file, workers, 4 * workers);
            }
            "BZ2" => {
                let _ = run_bz_file(&file, workers, 2 * workers);
            }
            "PL" => {
                let _ = run_pl(data_opt.as_ref().unwrap(), workers);
            }
            "JS_RawH" => {
                let mut f = ByteFolder::default();
                let _ = decode_js_slice(
                    data_opt.as_ref().unwrap(),
                    JsConfig::js_raw_h(workers),
                    Kernels::detect(),
                    |b| f.update(b),
                )
                .unwrap();
            }
            "JS_Pull" => {
                let mut f = ByteFolder::default();
                let _ = decode_js_slice(
                    data_opt.as_ref().unwrap(),
                    JsConfig::js_pull(workers),
                    Kernels::detect(),
                    |b| f.update(b),
                )
                .unwrap();
            }
            "JS_Stream" => {
                let mut f = ByteFolder::default();
                let fh = fs::File::open(&file).expect("open");
                let _ = decode_js_stream(fh, JsConfig::js_pull(workers), Kernels::detect(), |b| {
                    f.update(b)
                })
                .unwrap();
            }
            _ => panic!("unknown arm {arm}"),
        }
    }

    let (minflt0, _, ut0, st0) = process_stat_counters();
    let t0 = Instant::now();
    let mut tel = DecodeTelemetry::default();
    let (fold, len) = match arm.as_str() {
        "BZ" => {
            let (f, l, me, md) = run_bz_file(&file, workers, 4 * workers);
            tel.main_exec_ns = me;
            tel.main_delay_ns = md;
            (f, l)
        }
        "BZ2" => {
            let (f, l, me, md) = run_bz_file(&file, workers, 2 * workers);
            tel.main_exec_ns = me;
            tel.main_delay_ns = md;
            (f, l)
        }
        "PL" => {
            let (f, l, me, md) = run_pl(data_opt.as_ref().unwrap(), workers);
            tel.main_exec_ns = me;
            tel.main_delay_ns = md;
            (f, l)
        }
        "JS_RawH" => {
            let mut folder = ByteFolder::default();
            tel = decode_js_slice(
                data_opt.as_ref().unwrap(),
                JsConfig::js_raw_h(workers),
                Kernels::detect(),
                |b| folder.update(b),
            )
            .expect("JS_RawH");
            folder.finish()
        }
        "JS_Pull" => {
            let mut folder = ByteFolder::default();
            tel = decode_js_slice(
                data_opt.as_ref().unwrap(),
                JsConfig::js_pull(workers),
                Kernels::detect(),
                |b| folder.update(b),
            )
            .expect("JS_Pull");
            folder.finish()
        }
        "JS_Stream" => {
            let mut folder = ByteFolder::default();
            let fh = fs::File::open(&file).expect("open");
            tel = decode_js_stream(fh, JsConfig::js_pull(workers), Kernels::detect(), |b| {
                folder.update(b)
            })
            .expect("JS_Stream");
            folder.finish()
        }
        _ => panic!("unknown arm {arm}"),
    };
    let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let (minflt1, _, ut1, st1) = process_stat_counters();
    let hwm_kib = process_vm_hwm_kib();
    let minflt = minflt1.saturating_sub(minflt0);
    // Linux USER_HZ is 100 -> 10 ms per tick.
    let user_ms = ut1.saturating_sub(ut0) * 10;
    let sys_ms = st1.saturating_sub(st0) * 10;
    let cpu_ms = user_ms + sys_ms;

    println!(
        "SAMPLE\tarm={arm}\tw={workers}\twall_ms={wall_ms:.3}\tcpu_ms={cpu_ms}\tuser_ms={user_ms}\tsys_ms={sys_ms}\thwm_kib={hwm_kib}\tminflt={minflt}\tbytes={len}\tfold={fold}\tblocks={}\tprobe_bytes={}\thandover_bytes={}\tscout_ms={:.3}\thuff_ms={:.3}\tbwt_ms={:.3}\twait_ms={:.3}\tw_exec_ms={:.3}\tw_delay_ms={:.3}\tm_exec_ms={:.3}\tm_delay_ms={:.3}\tfirst_cert_us={:.1}\trunt_batches={}\trollbacks={}\tmax_win_kb={}",
        tel.blocks_decoded,
        tel.scout.probe_bytes_scanned,
        tel.handover_bytes,
        tel.scout_ns as f64 / 1e6,
        tel.worker_huff_ns as f64 / 1e6,
        tel.worker_bwt_ns as f64 / 1e6,
        tel.worker_wait_ns as f64 / 1e6,
        tel.worker_exec_ns as f64 / 1e6,
        tel.worker_delay_ns as f64 / 1e6,
        tel.main_exec_ns as f64 / 1e6,
        tel.main_delay_ns as f64 / 1e6,
        tel.time_to_first_cert_ns as f64 / 1e3,
        tel.runt_batches,
        tel.rollbacks,
        tel.max_compressed_window_bytes / 1024,
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: kraft-jump-scout-certificates <verify|discover|single> ...");
        std::process::exit(2);
    }
    match args[1].as_str() {
        "verify" => cmd_verify(&args[2..]),
        "discover" => cmd_discover(&args[2..]),
        "single" => cmd_single(&args[2..]),
        other => {
            eprintln!("unknown subcommand: {other}");
            std::process::exit(2);
        }
    }
}
