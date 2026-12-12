#![forbid(unsafe_code)]
use mibz2::{
    bwt::OpenCells,
    decode_block,
    stream::{Event, Scanner, SliceSource},
    BzReader, Kernels, Scratch,
};
use std::{
    fs,
    io::{BufRead, Cursor},
    sync::Arc,
    time::Instant,
};
#[derive(Default, PartialEq, Debug)]
struct Delivery {
    bytes: usize,
    blocks: usize,
    sum: u64,
    workers: usize,
    lazy: bool,
    window: u64,
}
impl Delivery {
    #[inline(never)]
    fn feed(&mut self, x: &[u8], check: Option<&[u8]>) {
        let bytes = std::hint::black_box(x);
        if let Some(raw) = check {
            let start = self.bytes % raw.len();
            assert!(bytes == &raw[start..start + bytes.len()]);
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
fn run(data: Source, route: &str, check: Option<&[u8]>) -> Delivery {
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
            "w3" => {
                BzReader::parallel_workers(input, 3, 3 * mibz2::parallel::SLOTS_PER_THREAD, k, true)
            }
            "d8" => BzReader::parallel(input, 8),
            "d10" => BzReader::parallel(input, 10),
            _ => panic!("bad route"),
        };
        let dec = rdr.parallel_decoder().unwrap();
        d.workers = dec.threads();
        d.lazy = dec.is_lazy();
        d.window = dec.window();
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
fn configure(mode: &str) {
    #[cfg(overlay)]
    {
        let variant = if cfg!(lean) { "L" } else { "T" };
        assert!(mode == "C" || mode == variant);
        mibz2::configure(mode == variant);
    }
    #[cfg(not(overlay))]
    assert!(mode == "S");
}
fn cpu() -> u64 {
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
fn peak() -> usize {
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
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let mode = &args[1];
    let route = &args[2];
    configure(mode);
    let mut input = fs::File::open(&args[3]).unwrap();
    let n = input.metadata().unwrap().len() as usize;
    let mut bytes = Vec::with_capacity(4 * n);
    assert_eq!(
        std::io::Read::read_to_end(&mut input, &mut bytes).unwrap(),
        n
    );
    for _ in 0..3 {
        bytes.extend_from_within(..n);
    }
    let data = Source(Arc::new(bytes));
    let verify = args.get(4).map(|s| fs::read(s).unwrap());
    let prior = if verify.is_none() {
        Some(run(data.clone(), route, None))
    } else {
        None
    };
    configure(mode);
    let start_cpu = cpu();
    let t = Instant::now();
    let d = run(data.clone(), route, verify.as_deref());
    let ms = t.elapsed().as_secs_f64() * 1000.;
    let ticks = cpu() - start_cpu;
    if let Some(w) = prior {
        assert_eq!(d, w);
    }
    assert_eq!(
        (d.bytes, d.blocks, d.sum),
        (838800784, 1724, 2207528678264994632)
    );
    #[cfg(overlay)]
    let [calls, tours, visits, capacity] = mibz2::stats();
    #[cfg(not(overlay))]
    let [calls, tours, visits, capacity] = [0usize; 4];
    let hwm = peak();
    println!("{mode}\t{route}\t{ms:.5}\t{ticks}\t{hwm}\t{}\t{}\t{}\t{}\t{}\t{}\t{calls}\t{tours}\t{visits}\t{capacity}",d.bytes,d.blocks,d.sum,d.workers,d.lazy,d.window);
}
