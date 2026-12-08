use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use rauzy_sparse_endpoints::{
    constructor::{construct, construct_auto, traced},
    index::{Dense, Endpoint, Sparse},
    lf_output,
};
use std::hint::black_box;
use std::time::Instant;

fn measured<I: Endpoint>(col: &[u8], primary: usize) -> (u128, usize, usize, Vec<u8>) {
    let start = Instant::now();
    let p = construct::<I>(black_box(col), primary, 8).unwrap();
    let out = p.emit();
    let elapsed = start.elapsed().as_nanos();
    black_box(&out);
    (elapsed, p.endpoint_bytes, p.terminal_capacity, out)
}
fn measured_auto(col: &[u8], primary: usize) -> (u128, usize, usize, Vec<u8>) {
    let start = Instant::now();
    let p = construct_auto(black_box(col), primary, 8).unwrap();
    let out = p.emit();
    let elapsed = start.elapsed().as_nanos();
    black_box(&out);
    (elapsed, p.endpoint_bytes, p.terminal_capacity, out)
}
fn main() {
    let args: Vec<String> = std::env::args().collect();
    assert!(
        args.len() >= 3,
        "MODE(check|bench|dense|sparse) FILE [REPEATS]"
    );
    let mode = &args[1];
    let repeats: usize = args.get(3).map_or(5, |s| s.parse().unwrap());
    let data = std::fs::read(&args[2]).unwrap();
    let mut scanner = Scanner::new(SliceSource(&data));
    let (mut ll, mut counts, mut syms) = (Vec::new(), [0u32; 256], Vec::new());
    let kernels = Kernels::detect();
    let mut blocks = 0;
    while let Event::Block { index, symbols, .. } = scanner.next(std::mem::take(&mut syms)).unwrap()
    {
        mtf::mtf(&symbols, &mut ll, &mut counts, kernels).unwrap();
        let p = symbols.orig_ptr as usize;
        let expected = lf_output(&ll, p);
        let n = ll.len();
        let r = 1 + ll.windows(2).filter(|w| w[0] != w[1]).count();
        if mode == "check" {
            let (dense, dt) = traced::<Dense>(&ll, p, 8);
            let (sparse, st) = traced::<Sparse>(&ll, p, 8);
            assert_eq!(dt, st, "block {index}");
            assert!(dense.same_grammar(&sparse));
            let auto = construct_auto(&ll, p, 8).unwrap();
            assert!(dense.same_grammar(&auto));
            assert_eq!(auto.emit(), expected);
            assert_eq!(dense.emit(), expected, "block {index}");
            assert_eq!(sparse.emit(), expected, "block {index}");
            println!(
                "check,{index},{n},{r},{},{},{},{}",
                dt.len(),
                dense.steps,
                dense.endpoint_bytes,
                sparse.endpoint_bytes
            );
        } else {
            for repeat in 0..repeats {
                let alternative = if mode == "bench-auto" {
                    "auto"
                } else {
                    "sparse"
                };
                let arms = if mode == "bench" || mode == "bench-auto" {
                    if repeat % 2 == 0 {
                        vec!["dense", alternative]
                    } else {
                        vec![alternative, "dense"]
                    }
                } else {
                    vec![mode.as_str()]
                };
                for arm in arms {
                    let (ns, endpoint, terminal, out) = match arm {
                        "dense" => measured::<Dense>(&ll, p),
                        "sparse" => measured::<Sparse>(&ll, p),
                        "auto" => measured_auto(&ll, p),
                        _ => panic!("unknown mode"),
                    };
                    assert_eq!(out, expected, "block {index}");
                    println!("{arm},{index},{repeat},{n},{r},{ns},{endpoint},{terminal}");
                }
            }
        }
        syms = symbols.syms;
        blocks += 1;
        if blocks == 20 {
            break;
        }
    }
}
