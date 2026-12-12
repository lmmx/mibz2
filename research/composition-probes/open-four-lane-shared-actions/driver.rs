//! Exactness, malformed-stream parity, and paired benchmark driver for Open 4-lane shared-action arms.
use mibz2::{
    bwt::OpenCells,
    decode, decode_block,
    stream::{Event, Scanner, SliceSource},
    BzReader, Kernels, Scratch,
};
use std::fs;
use std::io::{BufRead, Cursor};
use std::sync::Arc;
use std::time::Instant;

#[derive(Default, PartialEq, Eq, Debug)]
struct Delivery {
    bytes: usize,
    blocks: usize,
    sum: u64,
    workers: usize,
    lazy: bool,
    window: usize,
}

impl Delivery {
    fn feed(&mut self, bytes: &[u8], check: Option<&[u8]>) {
        if let Some(gold) = check {
            let off = self.bytes % gold.len();
            let mut rem = bytes;
            let mut pos = off;
            while !rem.is_empty() {
                let take = rem.len().min(gold.len() - pos);
                assert_eq!(
                    &rem[..take],
                    &gold[pos..pos + take],
                    "byte mismatch at byte {}",
                    self.bytes + (bytes.len() - rem.len())
                );
                rem = &rem[take..];
                pos = (pos + take) % gold.len();
            }
        }
        self.blocks += 1;
        self.bytes += bytes.len();
        let mut words = bytes.chunks_exact(8);
        let mut sum = self.sum;
        for w in &mut words {
            sum = sum.wrapping_add(u64::from_le_bytes(w.try_into().unwrap()));
        }
        for &x in words.remainder() {
            sum = sum.wrapping_add(u64::from(x));
        }
        self.sum = sum;
    }
}

#[derive(Clone)]
struct Source(Arc<Vec<u8>>);
impl AsRef<[u8]> for Source {
    fn as_ref(&self) -> &[u8] {
        self.0.as_slice()
    }
}

fn run_route(data: Source, route: &str, check: Option<&[u8]>) -> Delivery {
    let k = Kernels::detect();
    let mut d = Delivery::default();
    if route == "seq" {
        let mut scan = Scanner::new(SliceSource(data.as_ref()));
        let mut worker = Scratch::<OpenCells>::default();
        let mut syms = Vec::new();
        let mut out = Vec::new();
        while let Event::Block { symbols, .. } = scan.next(syms).unwrap() {
            out.clear();
            decode_block(&symbols, k, &mut worker, &mut out).unwrap();
            d.feed(&out, check);
            syms = symbols.syms;
        }
    } else {
        let input = Cursor::new(data);
        let mut rdr = match route {
            "w2" => {
                BzReader::parallel_workers(input, 2, 2 * mibz2::parallel::SLOTS_PER_THREAD, k, true)
            }
            "w3" => {
                BzReader::parallel_workers(input, 3, 3 * mibz2::parallel::SLOTS_PER_THREAD, k, true)
            }
            "d8" => BzReader::parallel(input, 8),
            _ => panic!("unknown route {route}"),
        };
        let dec = rdr.parallel_decoder().unwrap();
        d.workers = dec.threads();
        d.lazy = dec.is_lazy();
        d.window = dec.window() as usize;
        loop {
            let x = rdr.fill_buf().unwrap();
            if x.is_empty() {
                break;
            }
            d.feed(x, check);
            let n = x.len();
            rdr.consume(n);
        }
    }
    d
}

fn cpu_ticks() -> u64 {
    let s = fs::read_to_string("/proc/self/stat").unwrap();
    s.rsplit_once(')')
        .unwrap()
        .1
        .split_whitespace()
        .skip(11)
        .take(2)
        .map(|x| x.parse::<u64>().unwrap())
        .sum()
}

fn vm_hwm_kib() -> usize {
    fs::read_to_string("/proc/self/status")
        .unwrap()
        .lines()
        .find(|x| x.starts_with("VmHWM:"))
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap()
        .parse()
        .unwrap()
}

fn verify_malformed(bz2: &[u8]) {
    // 1. Truncated prefixes at multiple offsets
    for &cut in &[0usize, 1, 4, 10, 100, 1024, 65536, bz2.len() - 1] {
        if cut < bz2.len() {
            let res = decode(&bz2[..cut]);
            assert!(res.is_err(), "truncated len={cut} should error");
            let mut rdr = BzReader::parallel(Cursor::new(bz2[..cut].to_vec()), 2);
            let mut sink = Vec::new();
            assert!(
                std::io::Read::read_to_end(&mut rdr, &mut sink).is_err(),
                "parallel truncated len={cut} should error"
            );
        }
    }
    // 2. Single-bit flips across first 200 KiB of stream (CRC / Huffman / orig_ptr / magic errors)
    let mut bad_count = 0usize;
    let step = 4093usize;
    let mut pos = 14usize;
    while pos < bz2.len().min(200_000) {
        let mut flipped = bz2[..bz2.len().min(250_000)].to_vec();
        flipped[pos] ^= 0x80;
        let r_seq = decode(&flipped);
        let mut rdr = BzReader::parallel(Cursor::new(flipped), 2);
        let mut sink = Vec::new();
        let r_par = std::io::Read::read_to_end(&mut rdr, &mut sink);
        assert_eq!(r_seq.is_err(), r_par.is_err(), "seq vs par error mismatch at flip {pos}");
        if r_seq.is_err() {
            bad_count += 1;
        }
        pos += step;
    }
    assert!(bad_count > 30, "expected >30 flipped-stream rejections, got {bad_count}");
    println!("MALFORMED_OK\trejected={bad_count}");
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let mode = &args[1];
    let route = &args[2];
    let bz2_path = &args[3];

    if route == "malformed" {
        let bz2 = fs::read(bz2_path).unwrap();
        verify_malformed(&bz2);
        return;
    }

    let copies: usize = if route.ends_with("-x1") { 1 } else { 4 };
    let base_route = route.strip_suffix("-x1").unwrap_or(route);
    let raw = fs::read(bz2_path).unwrap();
    let n = raw.len();
    let mut bytes = Vec::with_capacity(copies * n);
    for _ in 0..copies {
        bytes.extend_from_slice(&raw);
    }
    let data = Source(Arc::new(bytes));
    let verify = args.get(4).map(|s| fs::read(s).unwrap());

    if verify.is_some() {
        let d = run_route(data.clone(), base_route, verify.as_deref());
        let expected_bytes = if copies == 1 { 209_700_196 } else { 838_800_784 };
        let expected_blocks = if copies == 1 { 431 } else { 1724 };
        assert_eq!(d.bytes, expected_bytes, "bytes mismatch");
        assert_eq!(d.blocks, expected_blocks, "blocks mismatch");
        if copies == 4 {
            assert_eq!(d.sum, 2_207_528_678_264_994_632, "x4 fold mismatch");
        }
        println!(
            "VERIFY_OK\t{mode}\t{route}\t{}\t{}\t{}\t{}\t{}\t{}",
            d.bytes, d.blocks, d.sum, d.workers, d.lazy, d.window
        );
        return;
    }

    // 1 untimed warmup pass, then 1 timed pass in the same fresh process
    let warm = run_route(data.clone(), base_route, None);
    let t_cpu0 = cpu_ticks();
    let t0 = Instant::now();
    let d = run_route(data.clone(), base_route, None);
    let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let ticks = cpu_ticks() - t_cpu0;
    assert_eq!(d, warm);
    if copies == 4 {
        assert_eq!(
            (d.bytes, d.blocks, d.sum),
            (838_800_784, 1724, 2_207_528_678_264_994_632)
        );
    } else {
        assert_eq!((d.bytes, d.blocks), (209_700_196, 431));
    }
    let hwm = vm_hwm_kib();
    println!(
        "{mode}\t{route}\t{wall_ms:.5}\t{ticks}\t{hwm}\t{}\t{}\t{}\t{}\t{}\t{}",
        d.bytes, d.blocks, d.sum, d.workers, d.lazy, d.window
    );
}
