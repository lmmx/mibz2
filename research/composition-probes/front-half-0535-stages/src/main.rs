use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, BLOCK_MAGIC};
use mibz2::{decode_block, decode_parallel, Kernels, Scratch};
use std::io::BufRead;
use std::path::Path;
use std::time::Instant;

fn crc_combine(combined: u32, block_crc: u32) -> u32 {
    combined.rotate_left(1) ^ block_crc
}

struct BitWriter {
    out: Vec<u8>,
    buf: u64,
    bits: u32,
}

impl BitWriter {
    fn new() -> Self {
        Self { out: Vec::new(), buf: 0, bits: 0 }
    }
    fn write(&mut self, val: u64, n: u32) {
        self.buf = (self.buf << n) | (val & ((1u64 << n) - 1));
        self.bits += n;
        while self.bits >= 8 {
            self.bits -= 8;
            self.out.push((self.buf >> self.bits) as u8);
        }
    }
    fn copy_bits(&mut self, data: &[u8], start: u64, end: u64) {
        let mut p = start;
        while p + 32 <= end {
            let mut br = Bits::at(data, p);
            let v = br.bits(32) as u64;
            self.write(v, 32);
            p += 32;
        }
        while p < end {
            let rem = (end - p) as u32;
            let mut br = Bits::at(data, p);
            self.write(br.bits(rem) as u64, rem);
            p += rem as u64;
        }
    }
    fn finish(mut self) -> Vec<u8> {
        if self.bits > 0 {
            self.out.push((self.buf << (8 - self.bits)) as u8);
        }
        self.out
    }
}

fn extract_window(path: &Path, level: u32, max_blocks: Option<usize>) -> (Vec<u8>, usize, usize) {
    let data = std::fs::read(path).unwrap();
    let k = Kernels::detect();
    let mut scratch: Scratch = Scratch::default();
    let mut want = Vec::new();
    let mut syms = Vec::new();
    let first = (0..data.len() as u64 * 8 - 48)
        .find(|&b| {
            let mut br = Bits::at(&data, b);
            ((br.bits(24) as u64) << 24 | br.bits(24) as u64) == BLOCK_MAGIC
        })
        .expect("no block magic found");
    let mut bit = first;
    let mut blocks = Vec::new();
    let mut combined = 0u32;
    let mut total_out = 0usize;
    loop {
        if let Some(mx) = max_blocks {
            if blocks.len() >= mx {
                break;
            }
        }
        let mut br = Bits::at(&data, bit);
        let item = read_item(&mut br, level, syms);
        if br.overran() {
            break;
        }
        let end = br.bit_pos();
        match item {
            Ok(Item::Block(b)) => {
                want.clear();
                let crc = decode_block(&b, k, &mut scratch, &mut want).expect("decode_block");
                combined = crc_combine(combined, crc);
                total_out += want.len();
                blocks.push((bit, end));
                syms = b.syms;
                bit = end;
            }
            Ok(Item::End { .. }) => {
                bit = end;
                if bit + 32 <= data.len() as u64 * 8 {
                    let next = (bit..data.len() as u64 * 8 - 48).find(|&b| {
                        let mut br2 = Bits::at(&data, b);
                        ((br2.bits(24) as u64) << 24 | br2.bits(24) as u64) == BLOCK_MAGIC
                    });
                    if let Some(nb) = next {
                        bit = nb;
                        syms = Vec::new();
                        continue;
                    }
                }
                break;
            }
            Err(_) => break,
        }
    }
    let mut w = BitWriter::new();
    w.write(b'B' as u64, 8);
    w.write(b'Z' as u64, 8);
    w.write(b'h' as u64, 8);
    w.write((b'0' + level as u8) as u64, 8);
    for (s, e) in &blocks {
        w.copy_bits(&data, *s, *e);
    }
    w.write(0x177245, 24);
    w.write(0x385090, 24);
    w.write(combined as u64, 32);
    (w.finish(), blocks.len(), total_out)
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &b in bytes {
        h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3);
    }
    h
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: probe <extract OUT IN... | extract-n N OUT IN | bench MODE THREADS CORPUS [REPS]> | bench-once MODE THREADS CORPUS");
        std::process::exit(2);
    }
    match args[1].as_str() {
        "extract" => {
            let out = Path::new(&args[2]);
            let mut stream = Vec::new();
            let (mut tot_b, mut tot_n) = (0, 0);
            for p in &args[3..] {
                let (s, nb, nn) = extract_window(Path::new(p), 9, None);
                eprintln!("{p}: {nb} blocks, {nn} decoded bytes, {} bz2 bytes", s.len());
                stream.extend_from_slice(&s);
                tot_b += nb;
                tot_n += nn;
            }
            std::fs::write(out, &stream).unwrap();
            eprintln!("TOTAL: {tot_b} blocks, {tot_n} decoded bytes, {} bz2 bytes", stream.len());
        }
        "extract-n" => {
            let max_b: usize = args[2].parse().unwrap();
            let out = Path::new(&args[3]);
            let p = Path::new(&args[4]);
            let (s, nb, nn) = extract_window(p, 9, Some(max_b));
            std::fs::write(out, &s).unwrap();
            eprintln!("{}: {nb} blocks, {nn} decoded bytes, {} bz2 bytes", args[4], s.len());
        }
        "bench-once" => {
            // Single decode per process for fair cold/fresh timing (hash verified outside timer).
            let mode = &args[2];
            let threads: usize = args[3].parse().unwrap();
            let corpus = std::fs::read(&args[4]).unwrap();
            let (dt, out_len, hash) = match mode.as_str() {
                "direct_i9" => {
                    let i9 = mibz2::parallel::Machine::of(10, 2, 20 << 20);
                    let t0 = Instant::now();
                    let out = mibz2::parallel::with_machine(i9, || {
                        decode_parallel(&corpus, threads)
                    })
                    .expect("decode_parallel");
                    let dt = t0.elapsed().as_secs_f64() * 1000.0;
                    let len = out.len();
                    let h = fnv1a(&out);
                    drop(out);
                    (dt, len, h)
                }
                "direct_i9_w4" => {
                    // Use Machine::of(10, 2, 20 << 20) with threads=10 vs check; actually direct_i9 runs threads=10
                    let i9 = mibz2::parallel::Machine::of(10, 2, 20 << 20);
                    let t0 = Instant::now();
                    let out = mibz2::parallel::with_machine(i9, || {
                        decode_parallel(&corpus, threads)
                    })
                    .expect("decode_parallel");
                    let dt = t0.elapsed().as_secs_f64() * 1000.0;
                    let len = out.len();
                    let h = fnv1a(&out);
                    drop(out);
                    (dt, len, h)
                }
                "stream_i9" => {
                    let i9 = mibz2::parallel::Machine::of(10, 2, 20 << 20);
                    let t0 = Instant::now();
                    let out = mibz2::parallel::with_machine(i9, || {
                        decode_parallel(&corpus, 8)
                    })
                    .expect("stream decode_parallel");
                    let dt = t0.elapsed().as_secs_f64() * 1000.0;
                    let len = out.len();
                    let h = fnv1a(&out);
                    drop(out);
                    (dt, len, h)
                }
                "par_fused" => {
                    let mut h = 0xcbf2_9ce4_8422_2325u64;
                    let mut n = 0usize;
                    let t0 = Instant::now();
                    let mut r = mibz2::BzReader::parallel_in_memory(corpus.clone(), threads);
                    loop {
                        let b = r.fill_buf().unwrap();
                        if b.is_empty() {
                            break;
                        }
                        let l = b.len();
                        n += l;
                        r.consume(l);
                    }
                    let dt = t0.elapsed().as_secs_f64() * 1000.0;
                    // Quick second verify not inside timer
                    let mut r2 = mibz2::BzReader::parallel_in_memory(corpus, threads);
                    loop {
                        let b = r2.fill_buf().unwrap();
                        if b.is_empty() {
                            break;
                        }
                        for &x in b {
                            h = (h ^ x as u64).wrapping_mul(0x100_0000_01b3);
                        }
                        let l = b.len();
                        r2.consume(l);
                    }
                    (dt, n, h)
                }
                "decode" => {
                    let t0 = Instant::now();
                    let out = mibz2::decode(&corpus).expect("decode");
                    let dt = t0.elapsed().as_secs_f64() * 1000.0;
                    let len = out.len();
                    let h = fnv1a(&out);
                    (dt, len, h)
                }
                _ => panic!("unknown mode: {mode}"),
            };
            println!("{mode}\t{threads}\t{dt:.3}\t{out_len}\t{hash:016x}");
        }
        "bench" => {
            let mode = &args[2];
            let threads: usize = args[3].parse().unwrap();
            let corpus = std::fs::read(&args[4]).unwrap();
            let reps: usize = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(1);
            let mut times = Vec::with_capacity(reps);
            let (mut out_len, mut hash) = (0usize, 0u64);
            for _ in 0..reps {
                let (dt, len, h) = match mode.as_str() {
                    "direct_i9" => {
                        let i9 = mibz2::parallel::Machine::of(10, 2, 20 << 20);
                        let t0 = Instant::now();
                        let out = mibz2::parallel::with_machine(i9, || {
                            decode_parallel(&corpus, threads)
                        })
                        .expect("decode_parallel");
                        let dt = t0.elapsed().as_secs_f64() * 1000.0;
                        let len = out.len();
                        let h = fnv1a(&out);
                        (dt, len, h)
                    }
                    "decode" => {
                        let t0 = Instant::now();
                        let out = mibz2::decode(&corpus).expect("decode");
                        let dt = t0.elapsed().as_secs_f64() * 1000.0;
                        let len = out.len();
                        let h = fnv1a(&out);
                        (dt, len, h)
                    }
                    "par_fused" => {
                        let mut n = 0usize;
                        let t0 = Instant::now();
                        let mut r = mibz2::BzReader::parallel_in_memory(corpus.clone(), threads);
                        loop {
                            let b = r.fill_buf().unwrap();
                            if b.is_empty() {
                                break;
                            }
                            let l = b.len();
                            n += l;
                            r.consume(l);
                        }
                        let dt = t0.elapsed().as_secs_f64() * 1000.0;
                        (dt, n, 0)
                    }
                    _ => panic!("unknown mode: {mode}"),
                };
                out_len = len;
                hash = h;
                times.push(dt);
            }
            for (i, t) in times.iter().enumerate() {
                println!("rep={i}\t{mode}\t{threads}\t{t:.3}\t{out_len}\t{hash:016x}");
            }
        }
        _ => panic!("unknown subcommand"),
    }
}
