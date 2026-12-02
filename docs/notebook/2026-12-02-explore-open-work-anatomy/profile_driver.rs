//! Deterministic profiling driver for cold OpenCells work anatomy (no src/ edits).
//! Modes:
//!   census <bz2>       - print per-block n, runs, r/n, takes_runs, OpenCells admission
//!   1t-clear <bz2>     - decode_block::<OpenCells> with out.clear() (mirrors block_costs.rs default)
//!   1t-keeplen <bz2>   - decode_block::<OpenCells> with out length preserved (mirrors KEEP_LEN=1)
//!   par <bz2> <t>      - mibz2::decode_parallel(data, t) (the production parallel worker path)
use mibz2::stream::{Event, Scanner, SliceSource};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: {} <census|1t-clear|1t-keeplen|par> <file.bz2> [threads]", args[0]);
        std::process::exit(2);
    }
    let mode = &args[1];
    let data = std::fs::read(&args[2]).unwrap();
    let k = mibz2::Kernels::detect();

    match mode.as_str() {
        "census" => {
            let mut sc = Scanner::new(SliceSource(&data));
            let mut syms = Vec::new();
            let mut runs = mibz2::runs::Runs::default();
            let mut idx = 0usize;
            let mut total_n = 0usize;
            let mut full_blks = 0usize;
            let mut runt_blks = 0usize;
            loop {
                let ev = sc.next(std::mem::take(&mut syms)).unwrap();
                let Event::Block { symbols: b, .. } = ev else { break };
                let tr = mibz2::runs::takes_runs(&b);
                let n = if tr {
                    mibz2::runs::front(&b, &mut runs, k).unwrap()
                } else {
                    b.syms.len()
                };
                if tr && n >= 64 * 1024 {
                    full_blks += 1;
                } else {
                    runt_blks += 1;
                }
                total_n += n;
                if idx < 30 {
                    println!("blk={idx:3} syms={:7} n={:7} syms/n={:.4} takes_runs={}",
                        b.syms.len(), n, b.syms.len() as f64 / n.max(1) as f64, tr);
                }
                syms = b.syms;
                idx += 1;
            }
            println!("TOTAL blks={idx} full_runs={full_blks} other/runt={runt_blks} total_n={total_n}");
        }
        "1t-clear" | "1t-keeplen" => {
            let clear = mode == "1t-clear";
            let mut scratch = mibz2::Scratch::<mibz2::bwt::OpenCells>::default();
            let mut sc = Scanner::new(SliceSource(&data));
            let mut syms = Vec::new();
            let mut out = Vec::new();
            let mut total = 0usize;
            loop {
                let ev = sc.next(std::mem::take(&mut syms)).unwrap();
                let Event::Block { symbols: b, .. } = ev else { break };
                if clear {
                    out.clear();
                }
                let before = out.len();
                mibz2::decode_block(&b, k, &mut scratch, &mut out).unwrap();
                total += out.len() - before;
                if !clear {
                    // match KEEP_LEN=1: keep out.len() at max decoded block size, do not grow unbounded
                    // Wait: block_costs.rs did NOT truncate out in KEEP_LEN=1, so decode_block appends!
                    // Here match block_costs.rs verbatim: do nothing to out when !clear.
                }
                std::hint::black_box(&out);
                syms = b.syms;
            }
            println!("decoded_bytes={total}");
        }
        "par" => {
            let threads: usize = args.get(3).map_or(2, |s| s.parse().unwrap());
            let out = mibz2::decode_parallel(&data, threads).unwrap();
            std::hint::black_box(&out);
            println!("decoded_bytes={}", out.len());
        }
        "par-open" => {
            let threads: usize = args.get(3).map_or(2, |s| s.parse().unwrap());
            let dec = mibz2::StreamDecoder::workers_with::<mibz2::bwt::OpenCells>(
                threads,
                4 * threads.max(1),
                k,
            );
            let mut total = 0usize;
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
                while let Some(b) = dec.read_block(spent).unwrap() {
                    total += b.len();
                    std::hint::black_box(&b);
                    spent = b;
                }
            });
            println!("decoded_bytes={total}");
        }
        _ => panic!("unknown mode {mode}"),
    }
}
