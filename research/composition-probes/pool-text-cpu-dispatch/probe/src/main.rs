use std::io::{BufRead, Cursor};
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use mibz2::bits::Bits;
use mibz2::block::{self, Item, BLOCK_MAGIC};
use mibz2::{bwt, decode_block, pooled, runs, BzReader, Kernels, Scratch, StreamDecoder};

fn read_proc_rusage() -> (f64, f64, i64, i64, i64, i64) {
    // Parse /proc/self/stat and /proc/self/status for user_ms, sys_ms, minflt, nvcsw, nivcsw, vmhwm_kib
    let stat = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    let fields: Vec<&str> = stat
        .rsplit_once(')')
        .map(|(_, r)| r.split_whitespace().collect())
        .unwrap_or_default();
    let ticks = 100.0;
    // After ')', index 0 is state (field 3):
    // field 10 = minflt -> index 7
    // field 14 = utime -> index 11
    // field 15 = stime -> index 12
    let minflt: i64 = fields.get(7).and_then(|s| s.parse().ok()).unwrap_or(0);
    let utime: f64 = fields.get(11).and_then(|s| s.parse().ok()).unwrap_or(0.0);
    let stime: f64 = fields.get(12).and_then(|s| s.parse().ok()).unwrap_or(0.0);

    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let mut vmhwm = 0i64;
    let mut nvcsw = 0i64;
    let mut nivcsw = 0i64;
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            vmhwm = rest
                .split_whitespace()
                .next()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
        } else if let Some(rest) = line.strip_prefix("voluntary_ctxt_switches:") {
            nvcsw = rest.trim().parse().unwrap_or(0);
        } else if let Some(rest) = line.strip_prefix("nonvoluntary_ctxt_switches:") {
            nivcsw = rest.trim().parse().unwrap_or(0);
        }
    }
    (
        utime / ticks * 1e3,
        stime / ticks * 1e3,
        minflt,
        nvcsw,
        nivcsw,
        vmhwm,
    )
}

#[derive(Default)]
struct BitWriter {
    bytes: Vec<u8>,
    acc: u64,
    bits: u32,
}

impl BitWriter {
    fn put(&mut self, val: u64, n: u32) {
        self.acc = (self.acc << n) | (val & ((1u64 << n) - 1));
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

fn build_wikidata(out_path: &str, windows: &[String]) {
    let mut combined_bz2 = Vec::new();
    let k = Kernels::detect();
    for path in windows {
        let data = std::fs::read(path).unwrap();
        let first = (0..data.len() as u64 * 8 - 48).find(|&b| {
            let mut br = Bits::at(&data, b);
            ((br.bits(24) as u64) << 24 | br.bits(24) as u64) == BLOCK_MAGIC
        });
        let Some(mut bit) = first else {
            continue;
        };
        let mut level = 9u32;
        let mut blocks: Vec<(u64, u64, u32)> = Vec::new();
        let mut want = Vec::new();
        let mut scratch: Scratch = Scratch::default();
        let mut syms = Vec::new();
        loop {
            let mut br = Bits::at(&data, bit);
            let item = block::read_item(&mut br, level, syms);
            if br.overran() {
                break;
            }
            let end = br.bit_pos();
            match item {
                Ok(Item::Block(b)) => {
                    let crc = decode_block(&b, k, &mut scratch, &mut want).unwrap();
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
                Err((e, _)) => panic!("{path}: {e}"),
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
        combined_bz2.extend_from_slice(&w.finish());
    }
    if let Some(p) = Path::new(out_path).parent() {
        std::fs::create_dir_all(p).unwrap();
    }
    std::fs::write(out_path, &combined_bz2).unwrap();
    eprintln!("wrote {out_path}: {} bytes", combined_bz2.len());
}

fn census(path: &str) {
    let data = std::fs::read(path).unwrap();
    let k = Kernels::detect();
    let cands = pooled::block_magics(&data, 4);
    let spans: Vec<_> = mibz2::scan(&data).map(|r| r.unwrap()).collect();
    let mut r = runs::Runs::default();
    let mut n_runs_route = 0usize;
    let mut n_col_route = 0usize;
    let mut n_open_outright = 0usize;
    let mut n_open_dense = 0usize;
    let mut n_seg_from_runs = 0usize;
    let mut total_syms = 0usize;
    let mut total_recs = 0usize;
    let mut total_rows = 0usize;
    let mut total_out = 0usize;
    let mut expanded_blocks = 0usize;
    let mut max_expand = 0isize;
    let mut scratch = Scratch::<bwt::OpenCells>::default();
    let mut out = Vec::new();
    let mut syms = Vec::new();
    let mut b_idx = 0usize;

    for sp in &spans {
        let mut br = Bits::at(&data, sp.start_bit);
        let Item::Block(b) = block::read_item(&mut br, sp.level, syms).unwrap() else {
            panic!("not block");
        };
        let tr = runs::takes_runs(&b);
        total_syms += b.syms.len();
        out.clear();
        let _crc = decode_block(&b, k, &mut scratch, &mut out).unwrap();
        total_out += out.len();
        if tr {
            n_runs_route += 1;
            let n = runs::front(&b, &mut r, k).unwrap();
            let recs = r.records().len();
            total_recs += recs;
            total_rows += n;
            let rn = recs as f64 / n.max(1) as f64;
            if rn >= 1.0 / 64.0 && rn < 0.10 {
                n_open_outright += 1;
            } else if rn >= 0.10 && rn < 0.21 {
                n_open_dense += 1;
            } else {
                n_seg_from_runs += 1;
            }
            let exp = out.len() as isize - n as isize;
            if exp > 0 {
                expanded_blocks += 1;
                max_expand = max_expand.max(exp);
            }
            if b_idx < 12 {
                println!(
                    "  blk {:3}: comp_bits={:7} syms={:6} max={:6} n={:6} out={:6} exp={:+6} takes_runs=1 recs={:6} r/n={:.4}",
                    b_idx,
                    sp.end_bit - sp.start_bit,
                    b.syms.len(),
                    b.max_len,
                    n,
                    out.len(),
                    exp,
                    recs,
                    rn
                );
            }
        } else {
            n_col_route += 1;
            let mut ll = Vec::new();
            let mut counts = [0u32; 256];
            let n = mibz2::mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
            total_rows += n;
            let exp = out.len() as isize - n as isize;
            if exp > 0 {
                expanded_blocks += 1;
                max_expand = max_expand.max(exp);
            }
            if b_idx < 12 {
                println!(
                    "  blk {:3}: comp_bits={:7} syms={:6} max={:6} n={:6} out={:6} exp={:+6} takes_runs=0",
                    b_idx,
                    sp.end_bit - sp.start_bit,
                    b.syms.len(),
                    b.max_len,
                    n,
                    out.len(),
                    exp
                );
            }
        }
        syms = b.syms;
        b_idx += 1;
    }
    println!(
        "SUMMARY {path}: comp_bytes={} blocks={} cands={} (false={}) decoded={} bits/row={:.3} syms/row={:.3} runs_route={} (open<0.10={} dense0.10-0.21={} seg>=0.21={}) col_route={} avg_r/n={:.4} expanded={}/{} max_exp={}",
        data.len(),
        spans.len(),
        cands.len(),
        cands.len().saturating_sub(spans.len()),
        total_out,
        (data.len() as f64 * 8.0) / total_rows.max(1) as f64,
        total_syms as f64 / total_rows.max(1) as f64,
        n_runs_route,
        n_open_outright,
        n_open_dense,
        n_seg_from_runs,
        n_col_route,
        if total_rows > 0 { total_recs as f64 / total_rows as f64 } else { 0.0 },
        expanded_blocks,
        spans.len(),
        max_expand,
    );
}

fn drain_reader<R: BufRead>(mut r: R) -> (usize, u64) {
    let mut total = 0usize;
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    loop {
        let buf = r.fill_buf().unwrap();
        let n = buf.len();
        if n == 0 {
            return (total, hash);
        }
        // cheap boundary check (first & last 8 bytes) so consumer overhead is ~0
        hash = hash.rotate_left(5) ^ (n as u64) ^ (buf[0] as u64) ^ ((buf[n - 1] as u64) << 8);
        total += n;
        r.consume(n);
    }
}

fn run_single(arm: &str, workers: usize, path: &str) {
    let data: Arc<[u8]> = Arc::from(std::fs::read(path).unwrap());
    let k = Kernels::detect();
    let (u0, s0, mf0, vc0, ivc0, _) = read_proc_rusage();
    let t0 = Instant::now();
    let (bytes, hash) = match arm {
        "stream_lent" => {
            let r = BzReader::parallel_workers(Cursor::new(data.clone()), workers, 4 * workers, k, true);
            drain_reader(r)
        }
        "stream_direct" => {
            // StreamDecoder without feeder thread overhead (feed from scoped thread like decode_parallel)
            let dec = StreamDecoder::workers(workers, 4 * workers, k, true);
            let dref: &[u8] = &data;
            std::thread::scope(|s| {
                s.spawn(|| {
                    for c in dref.chunks(4 << 20) {
                        let mut chunk = dec.spare();
                        chunk.clear();
                        chunk.extend_from_slice(c);
                        if dec.write(chunk).is_err() {
                            return;
                        }
                    }
                    dec.close();
                });
                let mut total = 0usize;
                let mut hash = 0xcbf2_9ce4_8422_2325u64;
                let mut buf = Vec::new();
                while let Some(b) = dec.read_block(buf).unwrap() {
                    let n = b.len();
                    hash = hash.rotate_left(5) ^ (n as u64) ^ (b[0] as u64) ^ ((b[n - 1] as u64) << 8);
                    total += n;
                    buf = b;
                }
                (total, hash)
            })
        }
        "pool_lent" => {
            let r = BzReader::parallel_in_memory_as(data.clone(), workers + 1, Some(workers));
            drain_reader(r)
        }
        "pool_into" => {
            let mut total = 0usize;
            let mut hash = 0xcbf2_9ce4_8422_2325u64;
            pooled::decode_pooled_with(&data, workers + 1, workers, |b| {
                let n = b.len();
                hash = hash.rotate_left(5) ^ (n as u64) ^ (b[0] as u64) ^ ((b[n - 1] as u64) << 8);
                total += n;
            })
            .unwrap();
            (total, hash)
        }
        "pool_inc" => {
            let mut total = 0usize;
            let mut hash = 0xcbf2_9ce4_8422_2325u64;
            let levers = mibz2::pooled_inc::Levers {
                window: 4 * workers,
                incremental: true,
            };
            mibz2::pooled_inc::decode_pooled_levers(&data, workers + 1, workers, levers, |b| {
                let n = b.len();
                hash = hash.rotate_left(5) ^ (n as u64) ^ (b[0] as u64) ^ ((b[n - 1] as u64) << 8);
                total += n;
            })
            .unwrap();
            (total, hash)
        }
        "finder" => {
            let cands = pooled::block_magics(&data, workers);
            (cands.len(), cands.first().copied().unwrap_or(0))
        }
        "seq" => {
            let r = BzReader::new(Cursor::new(data.clone()));
            drain_reader(r)
        }
        _ => panic!("unknown arm: {arm}"),
    };
    let wall_ms = t0.elapsed().as_secs_f64() * 1e3;
    let (u1, s1, mf1, vc1, ivc1, vmhwm) = read_proc_rusage();
    let user_ms = u1 - u0;
    let sys_ms = s1 - s0;
    println!(
        "{{\"arm\":\"{}\",\"workers\":{},\"wall_ms\":{:.3},\"user_ms\":{:.1},\"sys_ms\":{:.1},\"cpu_ms\":{:.1},\"minflt\":{},\"nvcsw\":{},\"nivcsw\":{},\"vmhwm_kib\":{},\"bytes\":{},\"hash\":\"{:016x}\"}}",
        arm,
        workers,
        wall_ms,
        user_ms,
        sys_ms,
        user_ms + sys_ms,
        mf1 - mf0,
        vc1 - vc0,
        ivc1 - ivc0,
        vmhwm,
        bytes,
        hash,
    );
}

fn validate_dispatch(workers: usize, paths: &[String]) {
    let k = Kernels::detect();
    for path in paths {
        let data: Arc<[u8]> = Arc::from(std::fs::read(path).unwrap());
        let mut pool_out = Vec::new();
        let stats = pooled::decode_pooled_with_stats(&data, workers + 1, workers, |b| {
            pool_out.extend_from_slice(b);
        })
        .unwrap();
        let mut stream_out = Vec::new();
        let mut sr = BzReader::parallel_workers(Cursor::new(data.clone()), 4, 16, k, true);
        std::io::Read::read_to_end(&mut sr, &mut stream_out).unwrap();
        assert_eq!(pool_out, stream_out, "byte mismatch on {path} (decode_pooled)");

        let mut lent_out = Vec::new();
        let mut lr = BzReader::parallel_in_memory_as(data.clone(), workers + 1, Some(workers));
        std::io::Read::read_to_end(&mut lr, &mut lent_out).unwrap();
        assert_eq!(lent_out, stream_out, "byte mismatch on {path} (parallel_in_memory)");

        // Malformed parity check: truncated at 3 points + bit flip
        for cut in [1usize, 7, data.len() / 2] {
            if data.len() > cut {
                let bad: Arc<[u8]> = Arc::from(&data[..data.len() - cut]);
                let mut e1 = Vec::new();
                let r1 = std::io::Read::read_to_end(
                    &mut BzReader::parallel_in_memory_as(bad.clone(), workers + 1, Some(workers)),
                    &mut e1,
                );
                let mut e2 = Vec::new();
                let r2 = std::io::Read::read_to_end(
                    &mut BzReader::parallel(Cursor::new(bad), workers + 1),
                    &mut e2,
                );
                assert_eq!(r1.is_ok(), r2.is_ok(), "trunc parity mismatch {path} cut={cut}");
                if let (Err(a), Err(b)) = (&r1, &r2) {
                    assert_eq!(a.kind(), b.kind(), "error kind mismatch {path} cut={cut}");
                    assert_eq!(e1, e2, "prefix bytes mismatch {path} cut={cut}");
                }
            }
        }

        let name = Path::new(path).file_name().unwrap().to_string_lossy();
        println!(
            "{name:<28} comp={:10} dec={:10} cands={:4} heavy={:4} req_w={:2} eff_w={:2} gate_calls={:3} gate_peak={:2} fb={} OK",
            data.len(),
            pool_out.len(),
            stats.candidates,
            stats.heavy_blocks,
            stats.requested_workers,
            stats.effective_workers,
            stats.gated_walks,
            stats.peak_gated_walks,
            stats.reuse.fallback,
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("build-wikidata") => build_wikidata(&args[2], &args[3..]),
        Some("census") => {
            for p in &args[2..] {
                census(p);
            }
        }
        Some("validate") => {
            let workers: usize = args[2].parse().unwrap();
            validate_dispatch(workers, &args[3..]);
        }
        Some("run") => {
            run_single(&args[2], args[3].parse().unwrap(), &args[4]);
        }
        _ => {
            eprintln!("usage: build-wikidata OUT WIN... | census FILE... | validate WORKERS FILE... | run ARM WORKERS FILE");
            std::process::exit(2);
        }
    }
}
