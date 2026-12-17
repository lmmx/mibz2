use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, BLOCK_MAGIC};
use mibz2::{decode_block, BzReader, Kernels, Scratch, TourMode};
use std::io::{BufRead, Read};
use std::path::Path;
use std::time::Instant;

struct BitWriter {
    out: Vec<u8>,
    buf: u64,
    n: u32,
}

impl BitWriter {
    fn new() -> Self {
        Self {
            out: Vec::new(),
            buf: 0,
            n: 0,
        }
    }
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

fn build_wikidata(win_dir: &Path, out_x1: &Path, out_x4: &Path) {
    let mut corpus = Vec::new();
    let mut total_blocks = 0usize;
    let mut total_bytes = 0usize;
    for wi in 0..12 {
        let path = win_dir.join(format!("w{wi:02}.bin"));
        let data = std::fs::read(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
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
            let item = read_item(&mut br, level, syms);
            if br.overran() {
                break;
            }
            let end = br.bit_pos();
            match item {
                Ok(Item::Block(b)) => {
                    let crc = decode_block(&b, Kernels::detect(), &mut scratch, &mut want)
                        .unwrap_or_else(|k| panic!("w{wi:02} bit {bit}: {k}"));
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
                Err((k, _)) => panic!("w{wi:02} bit {bit}: {k}"),
            }
        }
        let mut w = BitWriter::new();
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
        total_bytes += want.len();
        corpus.extend_from_slice(&stream);
    }
    if let Some(p) = out_x1.parent() {
        std::fs::create_dir_all(p).unwrap();
    }
    std::fs::write(out_x1, &corpus).unwrap();
    let mut x4 = Vec::with_capacity(corpus.len() * 4);
    for _ in 0..4 {
        x4.extend_from_slice(&corpus);
    }
    std::fs::write(out_x4, &x4).unwrap();
    eprintln!(
        "built wikidata: {total_blocks} blocks, {} compressed bytes, {total_bytes} decoded bytes (x4 = {} compressed)",
        corpus.len(),
        x4.len()
    );
}

#[inline(always)]
fn fold_bytes(mut h: u64, buf: &[u8]) -> u64 {
    // Fast word-wise fold (matches ab.rs-style consumer memory read without dominating CPU)
    let mut chunks = buf.chunks_exact(8);
    for c in &mut chunks {
        let w = u64::from_le_bytes(c.try_into().unwrap());
        h = h.rotate_left(5).wrapping_add(w).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }
    for &b in chunks.remainder() {
        h = h.rotate_left(7) ^ u64::from(b);
    }
    h
}

fn parse_mode(s: &str) -> TourMode {
    match s {
        "C0" | "stock" => TourMode::Stock,
        "A" | "deferred" => TourMode::DeferredConsumer,
        "B" | "worker-wide" => TourMode::WorkerProgramWide,
        "B2" | "worker-hoisted" => TourMode::WorkerProgramHoisted,
        "C" | "inplace-interval-wide" => TourMode::InplaceIntervalWide,
        "C2" | "inplace-interval-hoisted" => TourMode::InplaceIntervalHoisted,
        "D" | "inplace-fused-wide" => TourMode::InplaceFusedWide,
        other => panic!("unknown mode {other:?}"),
    }
}

fn run_bench(mode_str: &str, consume: &str, workers: usize, threads: usize, path: &str) {
    let mode = parse_mode(mode_str);
    let data = std::fs::read(path).unwrap_or_else(|e| panic!("read {path}: {e}"));
    let workers_opt = if workers == 0 { None } else { Some(workers) };

    let t0 = Instant::now();
    let mut r = BzReader::parallel_in_memory_mode(data, threads, workers_opt, mode);
    let mut total = 0usize;
    let mut chunks = 0usize;
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    match consume {
        "lent" => loop {
            let b = r.fill_buf().expect("fill_buf");
            let n = b.len();
            if n == 0 {
                break;
            }
            hash = fold_bytes(hash, b);
            total += n;
            chunks += 1;
            r.consume(n);
        },
        "lent-touch" => loop {
            let b = r.fill_buf().expect("fill_buf");
            let n = b.len();
            if n == 0 {
                break;
            }
            let mut i = 0;
            while i < n {
                hash = hash.wrapping_mul(31).wrapping_add(u64::from(b[i]));
                i += 4096;
            }
            hash = hash.wrapping_mul(31).wrapping_add(u64::from(b[n - 1]));
            total += n;
            chunks += 1;
            r.consume(n);
        },
        "read" => {
            let mut buf = vec![0u8; 64 << 10];
            loop {
                let n = r.read(&mut buf).expect("read");
                if n == 0 {
                    break;
                }
                hash = fold_bytes(hash, &buf[..n]);
                total += n;
                chunks += 1;
            }
        }
        other => panic!("unknown consume mode {other:?}"),
    }
    let wall_ms = t0.elapsed().as_secs_f64() * 1e3;
    drop(r);
    println!(
        "{{\"mode\":\"{mode_str}\",\"consume\":\"{consume}\",\"workers\":{workers},\"threads\":{threads},\"wall_ms\":{wall_ms:.4},\"bytes\":{total},\"chunks\":{chunks},\"hash\":\"{hash:016x}\"}}"
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("build-wikidata") => {
            build_wikidata(
                Path::new(&args[2]),
                Path::new(&args[3]),
                Path::new(&args[4]),
            );
        }
        Some("bench") => {
            let mode = &args[2];
            let consume = &args[3];
            let workers: usize = args[4].parse().unwrap();
            let threads: usize = args[5].parse().unwrap();
            let path = &args[6];
            run_bench(mode, consume, workers, threads, path);
        }
        Some("stage-attrib") => {
            let data = std::fs::read(&args[2]).unwrap();
            mibz2::diagnose_stage_breakdown(&data);
        }
        _ => {
            eprintln!("usage:\n  build-wikidata <win_dir> <out_x1> <out_x4>\n  bench <mode> <lent|lent-touch|read> <workers> <threads> <path>\n  stage-attrib <path>");
            std::process::exit(2);
        }
    }
}
