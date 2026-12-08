#![forbid(unsafe_code)]
use mibz2::bwt::{InverseBwt, Plain};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use rauzy_ready_dedup::{candidate, reference};
use std::hint::black_box;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = args
        .get(1)
        .expect("usage: probe INPUT.bz2 [REPEATS=5] [ARM=all|reference|eval|dedup]");
    let repeats: usize = args.get(2).map_or(5, |s| s.parse().unwrap());
    let selected = args.get(3).map(String::as_str).unwrap_or("all");
    assert!(repeats > 0, "repeats must be positive");
    assert!(
        ["all", "reference", "eval", "dedup"].contains(&selected),
        "unknown arm"
    );
    let load_start = Instant::now();
    let data = std::fs::read(path).expect("read");
    let k = Kernels::detect();
    let mut scanner = Scanner::new(SliceSource(&data));
    let mut col = Vec::new();
    let mut counts = [0; 256];
    let mut syms = Vec::new();
    let mut blocks = Vec::new();
    while let Event::Block { symbols: b, .. } = scanner.next(std::mem::take(&mut syms)).unwrap() {
        mtf::mtf(&b, &mut col, &mut counts, k).unwrap();
        let mut want = Vec::new();
        Plain::default().invert(&col, &counts, b.orig_ptr, &mut want);
        blocks.push((col.clone(), counts, b.orig_ptr, want));
        syms = b.syms;
    }
    eprintln!(
        "acquisition_and_oracle_ns={} blocks={} bytes={}",
        load_start.elapsed().as_nanos(),
        blocks.len(),
        blocks.iter().map(|b| b.0.len()).sum::<usize>()
    );
    println!("round\tblock\tn\tarm\tconstruct_ns\temit_ns\ttotal_ns\tsteps\tpaid\tticks\tperiod\tgrammar_capacity_bytes\tterminal_capacity_bytes\texact");
    // Exactness is checked on every timed result. Independent construction and consumer;
    // oracle/scanning are never part of the advertised C+E comparison.
    for round in 0..repeats {
        for (bi, (col, _counts, p, want)) in blocks.iter().enumerate() {
            let arms = if round % 2 == 0 {
                ["reference", "eval", "dedup"]
            } else {
                ["dedup", "eval", "reference"]
            };
            for arm in arms {
                if selected != "all" && selected != arm {
                    continue;
                }
                let t = Instant::now();
                macro_rules! measure {
                    ($make:expr) => {{
                        let product = $make(black_box(col), *p as usize, 8).unwrap();
                        let c = t.elapsed().as_nanos();
                        let et = Instant::now();
                        let got = product.emit();
                        let e = et.elapsed().as_nanos();
                        let stats = (
                            product.steps,
                            product.paid,
                            product.ticks,
                            product.period(),
                            product.representation_bytes(),
                            product.terminal_capacity,
                        );
                        drop(product);
                        (got, c, e, stats, t.elapsed().as_nanos())
                    }};
                }
                let (got, c, e, stats, total) = match arm {
                    "reference" => measure!(reference::construct),
                    "eval" => measure!(candidate::construct::<false>),
                    "dedup" => measure!(candidate::construct::<true>),
                    _ => unreachable!(),
                };
                assert_eq!(&got, want, "block={bi} arm={arm}");
                black_box(&got);
                println!(
                    "{round}\t{bi}\t{}\t{arm}\t{c}\t{e}\t{total}\t{}\t{}\t{}\t{}\t{}\t{}\ttrue",
                    col.len(),
                    stats.0,
                    stats.1,
                    stats.2,
                    stats.3,
                    stats.4,
                    stats.5
                );
            }
        }
    }
    if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
        for line in status
            .lines()
            .filter(|l| l.starts_with("VmHWM:") || l.starts_with("VmRSS:"))
        {
            eprintln!("{line}");
        }
    }
}
