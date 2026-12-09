#![forbid(unsafe_code)]
use mibz2::bwt::{InverseBwt, OpenCells, Plain};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use rauzy_initial_sweep::{combined, dedup, reference};
use std::hint::black_box;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = args.get(1).expect(
        "usage: probe INPUT.bz2 [REPEATS=5] [ARM=all|reference|dedup|combined1|combined2|open]",
    );
    let repeats: usize = args.get(2).map_or(5, |s| s.parse().unwrap());
    let selected = args.get(3).map(String::as_str).unwrap_or("all");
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
    println!("round\tblock\tn\tarm\tconstruct_ns\temit_ns\ttotal_ns\tsteps\tpaid\tticks\tperiod\tgrammar_capacity_bytes\tterminal_capacity_bytes\tsweep_steps\tsweep_scans\texact");
    // Exactness is checked on every timed result. Independent construction and consumer;
    // oracle/scanning are never part of the advertised C+E comparison.
    for round in 0..repeats {
        for (bi, (col, counts, p, want)) in blocks.iter().enumerate() {
            let arms = if round % 2 == 0 {
                ["reference", "dedup", "combined1", "combined2", "open"]
            } else {
                ["open", "combined2", "combined1", "dedup", "reference"]
            };
            for arm in arms {
                if selected != "all" && selected != arm {
                    continue;
                }
                let t = Instant::now();
                if arm == "open" {
                    let mut state = OpenCells::default();
                    let mut got = Vec::new();
                    state.invert(black_box(col), counts, *p, &mut got);
                    drop(state);
                    let elapsed = t.elapsed().as_nanos();
                    assert_eq!(&got, want, "block={bi} arm={arm}");
                    black_box(&got);
                    println!(
                        "{round}\t{bi}\t{}\t{arm}\t0\t0\t{elapsed}\t0\t0\t0\t0\t0\t0\t0\t0\ttrue",
                        col.len()
                    );
                } else {
                    let (got, c, e, stats, total) = if arm == "reference" {
                        let product = reference::construct(black_box(col), *p as usize, 8).unwrap();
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
                            0,
                            0,
                        );
                        drop(product);
                        (got, c, e, stats, t.elapsed().as_nanos())
                    } else if arm == "dedup" {
                        let product =
                            dedup::construct::<true>(black_box(col), *p as usize, 8).unwrap();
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
                            0,
                            0,
                        );
                        drop(product);
                        (got, c, e, stats, t.elapsed().as_nanos())
                    } else {
                        let sweeps = if arm == "combined1" { 1 } else { 2 };
                        let product =
                            combined::construct::<true>(black_box(col), *p as usize, 8, sweeps)
                                .unwrap();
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
                            product.sweep_steps,
                            product.sweep_scans,
                        );
                        drop(product);
                        (got, c, e, stats, t.elapsed().as_nanos())
                    };
                    assert_eq!(&got, want, "block={bi} arm={arm}");
                    black_box(&got);
                    println!(
                        "{round}\t{bi}\t{}\t{arm}\t{c}\t{e}\t{total}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\ttrue",
                        col.len(),
                        stats.0,
                        stats.1,
                        stats.2,
                        stats.3,
                        stats.4,
                        stats.5,
                        stats.6,
                        stats.7
                    );
                }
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
