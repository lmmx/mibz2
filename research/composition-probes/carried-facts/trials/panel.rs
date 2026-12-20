//! Decoder panel, built once with stage clocks and once without.
#![forbid(unsafe_code)]
use super::*;
use std::cell::{Cell, RefCell};
use std::time::Instant;

struct Graph {
    mark: u32,
    bits: u32,
    lens: Vec<u8>,
    inline: Vec<[u8; 16]>,
    spelling: Vec<u8>,
    edges: Vec<u32>,
}

thread_local! {
    static SELECT:Cell<bool> = const{Cell::new(false)};
    static CHECK:Cell<bool> = const{Cell::new(true)};
    static GRAPH:RefCell<Option<Graph>> = const{RefCell::new(None)};
    static TIMES:Cell<[u64;2]> = const{Cell::new([0;2])};
    static BILL:Cell<[usize;4]> = const{Cell::new([0;4])};
    static APPLIED:Cell<usize> = const{Cell::new(0)};
    static FINISHED:Cell<usize> = const{Cell::new(0)};
}
pub(crate) fn selected() -> bool {
    SELECT.get()
}
pub(crate) fn checking() -> bool {
    CHECK.get()
}
pub(crate) fn finished() {
    FINISHED.set(FINISHED.get() + 1);
}
pub(crate) fn ledger(x: [usize; 4]) {
    BILL.set(x);
}
#[allow(dead_code)]
pub(crate) fn add(i: usize, ns: u64) {
    let mut t = TIMES.get();
    t[i] += ns;
    TIMES.set(t);
}

pub(crate) fn capture(
    mark: u32,
    bits: u32,
    lens: &[u8],
    inline: &[[u8; 16]],
    spelling: &[u8],
    edges: &[u32],
    changed: bool,
) {
    APPLIED.set(APPLIED.get() + 1);
    if !checking() {
        return;
    }
    assert_eq!(changed, selected());
    if !changed {
        let g = Graph {
            mark,
            bits,
            lens: lens.to_vec(),
            inline: inline.to_vec(),
            spelling: spelling.to_vec(),
            edges: edges.to_vec(),
        };
        assert!(GRAPH.replace(Some(g)).is_none());
    } else {
        let g = GRAPH.take().unwrap();
        assert_eq!((g.mark, g.bits), (mark, bits));
        assert!(g.lens == lens);
        assert!(g.inline == inline);
        assert!(g.spelling == spelling);
        assert!(g.edges == edges);
    }
}

struct Input {
    symbols: block::CompactSymbols,
    extent: std::ops::Range<usize>,
    group: usize,
    expected: [usize; 3],
}
#[derive(Default)]
struct Arm {
    scratch: Scratch<bwt::OpenCells>,
    out: Vec<u8>,
}
impl Arm {
    fn decode(&mut self, input: &mut Input, k: Kernels) -> [u64; 3] {
        let mut sent = None;
        let reuse = std::mem::take(&mut self.out);
        TIMES.set([0; 2]);
        let begin = Instant::now();
        let value = decode_owned(&mut input.symbols, k, &mut self.scratch, |n, syms| {
            sent = Some(syms);
            let mut v = reuse;
            v.reserve(n.saturating_sub(v.len()));
            v
        });
        let dt = begin.elapsed().as_nanos() as u64;
        self.out = value.unwrap(); // Includes the worker's comparison to the stored CRC.
        if let Some(s) = sent {
            input.symbols.syms = s;
        }
        std::hint::black_box(&self.out);
        let [producer, consumer] = TIMES.get();
        [producer, consumer, dt]
    }
}

pub fn run(compressed: &[u8], reference: &[u8], fields: [&str; 3], kernel: bool) {
    let k = Kernels::detect();
    let mut blocks = Vec::new();
    let mut scan = stream::Scanner::new(stream::SliceSource(compressed));
    let mut rows = include_str!("counts.tsv").lines();
    let header = rows.next().unwrap();
    let col = |field| header.split('\t').position(|s| s == field).unwrap();
    let (mut start, mut open) = (0, 0);
    while let stream::CompactEvent::Block { index, symbols, .. } =
        scan.next_compact(block::SymBuf::default()).unwrap()
    {
        let data: Vec<usize> = rows
            .next()
            .unwrap()
            .split('\t')
            .map(|s| s.parse().unwrap())
            .collect();
        assert_eq!(index as usize, data[0]);
        let group = if data[col("m")] == 0 {
            2
        } else {
            open += 1;
            usize::from(open > 117)
        };
        let end = start + data[1];
        let expected = fields.map(|s| data[col(s)]);
        blocks.push(Input {
            symbols,
            extent: start..end,
            group,
            expected,
        });
        start = end;
    }
    assert_eq!((blocks.len(), open, start), (431, 233, reference.len()));
    assert!(rows.next().is_none());
    let mut arms = [Arm::default(), Arm::default()];
    let mut tally = [0usize; 4];
    for input in &mut blocks {
        for (a, arm) in arms.iter_mut().enumerate() {
            SELECT.set(a == 1);
            APPLIED.set(0);
            FINISHED.set(0);
            BILL.set([0; 4]);
            let t = arm.decode(input, k);
            let on = input.group != 2;
            assert_eq!(APPLIED.get(), usize::from(on));
            assert_eq!(FINISHED.get(), usize::from(on));
            assert!(arm.out == reference[input.extent.clone()]);
            assert_eq!([t[0] > 0, t[1] > 0], [on && kernel; 2]);
            if on && a == 1 {
                let bill = BILL.get();
                assert_eq!(&bill[..3], &input.expected);
                for i in 0..3 {
                    tally[i] += bill[i];
                }
                tally[3] = tally[3].max(bill[3]);
            }
        }
        assert!(GRAPH.take().is_none());
    }
    CHECK.set(false);
    eprintln!("431/431 both arms match {} bytes and stored CRCs, 233/233 exact structures, 0 retries, {fields:?} and peak ticket capacity in bytes {tally:?}",reference.len());

    println!("round\tarm\tgroup\tproduce_ns\tconsume_ns\tworker_ns");
    for r in 0..15 {
        for a in [r % 2, 1 - r % 2] {
            SELECT.set(a == 1);
            APPLIED.set(0);
            FINISHED.set(0);
            let mut ns = [[0u64; 3]; 3];
            for input in &mut blocks {
                let dt = arms[a].decode(input, k);
                for (out, t) in ns[input.group].iter_mut().zip(dt) {
                    *out += t;
                }
            }
            assert_eq!((APPLIED.get(), FINISHED.get()), (233, 233));
            for (name, [p, c, w]) in ["training", "held", "other"].into_iter().zip(ns) {
                let arm = ["control", "trial"][a];
                println!("{r}\t{arm}\t{name}\t{p}\t{c}\t{w}");
            }
        }
    }
}
