#![forbid(unsafe_code)]

use std::io::Read;
use std::path::Path;
use std::time::Instant;

use mibz2::{bits::Bits, block, decode_block, Kernels, Scratch};

struct BitWriter {
    out: Vec<u8>,
    buf: u64,
    n: u32,
}

impl Default for BitWriter {
    fn default() -> Self {
        Self {
            out: Vec::new(),
            buf: 0,
            n: 0,
        }
    }
}

impl BitWriter {
    fn put(&mut self, val: u64, bits: u32) {
        self.buf = (self.buf << bits) | (val & ((1u64 << bits).wrapping_sub(1)));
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

fn materialize(win_dir: &Path, out_path: &Path) {
    let k = Kernels::detect();
    let mut full = Vec::new();
    for idx in 0..12 {
        let p = win_dir.join(format!("w{idx:02}.bin"));
        let data = std::fs::read(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()));
        let first = (0..data.len() as u64 * 8 - 48).find(|&b| {
            let mut br = Bits::at(&data, b);
            ((br.bits(24) as u64) << 24 | br.bits(24) as u64) == block::BLOCK_MAGIC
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
                Ok(block::Item::Block(b)) => {
                    let crc = decode_block(&b, k, &mut scratch, &mut want)
                        .unwrap_or_else(|e| panic!("w{idx:02} bit {bit}: {e}"));
                    blocks.push((bit, end, crc));
                    syms = b.syms;
                    bit = end;
                }
                Ok(block::Item::End(_)) => {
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
                Err((e, _)) => panic!("w{idx:02} bit {bit}: {e}"),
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
        full.extend_from_slice(&w.finish());
    }
    std::fs::write(out_path, &full).unwrap();
    eprintln!(
        "materialized {} bytes to {}",
        full.len(),
        out_path.display()
    );
}

fn fold_le64(data: &[u8]) -> u64 {
    let mut acc = 0u64;
    let mut it = data.chunks_exact(8);
    for c in &mut it {
        acc = acc.wrapping_add(u64::from_le_bytes(c.try_into().unwrap()));
    }
    for &b in it.remainder() {
        acc = acc.wrapping_add(b as u64);
    }
    acc
}

fn proc_stat_fields() -> (u64, u64, u64) {
    let s = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    let rpar = s.rfind(')').unwrap_or(0);
    let parts: Vec<&str> = s[rpar + 2..].split_whitespace().collect();
    let minflt = parts.get(7).and_then(|x| x.parse().ok()).unwrap_or(0);
    let utime = parts.get(11).and_then(|x| x.parse().ok()).unwrap_or(0);
    let stime = parts.get(12).and_then(|x| x.parse().ok()).unwrap_or(0);
    (minflt, utime, stime)
}

fn vm_hwm_kib() -> u64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    for line in s.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            if let Some(v) = rest.split_whitespace().next().and_then(|x| x.parse().ok()) {
                return v;
            }
        }
    }
    0
}

fn read_reader_borrowed<R: std::io::BufRead>(mut r: R) -> (usize, u64) {
    let mut total = 0usize;
    let mut fold = 0u64;
    loop {
        let slice = r.fill_buf().expect("fill_buf");
        let n = slice.len();
        if n == 0 {
            break;
        }
        total += n;
        fold = fold.wrapping_add(fold_le64(slice));
        r.consume(n);
    }
    (total, fold)
}

fn run_bench(mode: &str, path: &Path, workers: usize, warmup: usize, iters: usize) {
    let data: std::sync::Arc<[u8]> = std::sync::Arc::from(std::fs::read(path).expect("read bz2"));
    for _ in 0..warmup {
        match mode {
            "pool_vec" => {
                let out = mibz2::pooled::decode_pooled(&data, workers).expect("decode_pooled");
                std::hint::black_box(fold_le64(&out));
            }
            "pool_reader" => {
                let r = mibz2::BzReader::parallel_in_memory_as(
                    std::sync::Arc::clone(&data),
                    workers + 1,
                    Some(workers),
                );
                std::hint::black_box(read_reader_borrowed(r));
            }
            "parallel_vec" => {
                let out = mibz2::decode_parallel(&data, workers).expect("decode_parallel");
                std::hint::black_box(fold_le64(&out));
            }
            "seq" => {
                let out = mibz2::decode(&data).expect("decode");
                std::hint::black_box(fold_le64(&out));
            }
            _ => panic!("unknown mode {mode}"),
        }
    }
    #[cfg(feature = "ofp-meter")]
    {
        mibz2::ofp_reset_meter();
    }
    for it in 0..iters {
        let (mf0, u0, s0) = proc_stat_fields();
        let t0 = Instant::now();
        let (bytes, fold) = match mode {
            "pool_vec" => {
                let out = mibz2::pooled::decode_pooled(&data, workers).expect("decode_pooled");
                (out.len(), fold_le64(&out))
            }
            "pool_reader" => {
                let r = mibz2::BzReader::parallel_in_memory_as(
                    std::sync::Arc::clone(&data),
                    workers + 1,
                    Some(workers),
                );
                read_reader_borrowed(r)
            }
            "parallel_vec" => {
                let out = mibz2::decode_parallel(&data, workers).expect("decode_parallel");
                (out.len(), fold_le64(&out))
            }
            "seq" => {
                let out = mibz2::decode(&data).expect("decode");
                (out.len(), fold_le64(&out))
            }
            _ => panic!("unknown mode {mode}"),
        };
        let wall_ns = t0.elapsed().as_nanos() as u64;
        let (mf1, u1, s1) = proc_stat_fields();
        let hwm = vm_hwm_kib();
        println!(
            "ITER\t{mode}\t{workers}\t{it}\t{wall_ns}\t{bytes}\t{fold}\t{}\t{}\t{}\t{hwm}",
            mf1.saturating_sub(mf0),
            u1.saturating_sub(u0),
            s1.saturating_sub(s0)
        );
    }
    #[cfg(feature = "ofp-meter")]
    {
        mibz2::ofp_print_meter();
    }
}

fn verify_stream(bz_path: &Path, raw_path: &Path) {
    let data: std::sync::Arc<[u8]> =
        std::sync::Arc::from(std::fs::read(bz_path).expect("read bz2"));
    let raw = std::fs::read(raw_path).expect("read raw");
    let expected_fold = fold_le64(&raw);

    let out_pool1 = mibz2::pooled::decode_pooled(&data, 1).expect("pool 1");
    assert_eq!(out_pool1, raw, "pool 1 byte mismatch");
    let out_pool2 = mibz2::pooled::decode_pooled(&data, 2).expect("pool 2");
    assert_eq!(out_pool2, raw, "pool 2 byte mismatch");
    let out_par2 = mibz2::decode_parallel(&data, 2).expect("parallel 2");
    assert_eq!(out_par2, raw, "parallel 2 byte mismatch");
    let mut r = mibz2::BzReader::parallel_in_memory_as(std::sync::Arc::clone(&data), 3, Some(2));
    let mut rb_out = Vec::with_capacity(raw.len());
    r.read_to_end(&mut rb_out).expect("reader read_to_end");
    assert_eq!(rb_out, raw, "reader byte mismatch");

    // Malformed checks
    assert!(mibz2::pooled::decode_pooled(&data[..data.len() / 2], 2).is_err());
    let mut bad = data.to_vec();
    bad[12] ^= 0xFF;
    assert!(mibz2::pooled::decode_pooled(&bad, 2).is_err());
    let mut bad_magic = data.to_vec();
    bad_magic[0] = b'X';
    assert!(mibz2::pooled::decode_pooled(&bad_magic, 2).is_err());

    println!(
        "VERIFY_OK\tbytes={}\tfold={expected_fold}\tmalformed=3/3",
        raw.len()
    );
    #[cfg(feature = "ofp-meter")]
    {
        mibz2::ofp_print_meter();
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(|s| s.as_str()) {
        Some("materialize") => {
            materialize(Path::new(&args[2]), Path::new(&args[3]));
        }
        Some("bench") => {
            let mode = &args[2];
            let path = Path::new(&args[3]);
            let workers: usize = args[4].parse().unwrap();
            let warmup: usize = args[5].parse().unwrap();
            let iters: usize = args[6].parse().unwrap();
            run_bench(mode, path, workers, warmup, iters);
        }
        Some("verify") => {
            verify_stream(Path::new(&args[2]), Path::new(&args[3]));
        }
        _ => {
            eprintln!("usage: driver materialize|bench|verify ...");
            std::process::exit(2);
        }
    }
}
