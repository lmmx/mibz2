use super::*;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

static SELECT: AtomicBool = AtomicBool::new(false);
static APPLIED: AtomicUsize = AtomicUsize::new(0);
static RETRY: AtomicUsize = AtomicUsize::new(0);

pub(crate) fn rank_enabled() -> bool {
    SELECT.load(Relaxed)
}
pub(crate) fn constructed() {
    APPLIED.fetch_add(1, Relaxed);
}
pub(crate) fn retried() {
    RETRY.fetch_add(1, Relaxed);
}

struct Input {
    b: block::CompactSymbols,
    start: usize,
    end: usize,
    group: usize,
}

#[derive(Default)]
struct Arm {
    scratch: Scratch<bwt::OpenCells>,
    out: Vec<u8>,
}

impl Arm {
    fn run(
        &mut self,
        rank: bool,
        corpus: &mut [Input],
        k: Kernels,
        expected: Option<&[u8]>,
    ) -> [u64; 3] {
        SELECT.store(rank, Relaxed);
        APPLIED.store(0, Relaxed);
        RETRY.store(0, Relaxed);
        let mut ns = [0; 3];
        for input in corpus.iter_mut() {
            let mut sent = None;
            let given = std::mem::take(&mut self.out);
            let before = APPLIED.load(Relaxed);
            let start = Instant::now();
            let value = decode_owned(&mut input.b, k, &mut self.scratch, |n, s| {
                sent = Some(s);
                let mut v = given;
                v.reserve(n.saturating_sub(v.len()));
                v
            });
            let dt = start.elapsed();
            self.out = value.unwrap();
            ns[input.group] += dt.as_nanos() as u64;
            if let Some(reference) = expected {
                assert_eq!(
                    APPLIED.load(Relaxed) - before,
                    usize::from(input.group != 2)
                );
                assert!(self.out == reference[input.start..input.end]);
            }
            if let Some(s) = sent {
                input.b.syms = s;
            }
            std::hint::black_box(&self.out);
        }
        assert_eq!(APPLIED.load(Relaxed), 233);
        assert_eq!(RETRY.load(Relaxed), 0);
        ns
    }
}

pub fn run(compressed: &[u8], counts: &str) {
    let k = Kernels::detect();
    let expected = decode(compressed).unwrap();
    let mut blocks = Vec::new();
    let mut scan = stream::Scanner::new(stream::SliceSource(compressed));
    let mut rows = counts.lines().skip(1);
    let (mut start, mut open) = (0, 0);
    while let stream::CompactEvent::Block { index, symbols, .. } =
        scan.next_compact(block::SymBuf::default()).unwrap()
    {
        let row: Vec<usize> = rows
            .next()
            .unwrap()
            .split('\t')
            .take(4)
            .map(|x| x.parse().unwrap())
            .collect();
        assert_eq!(row[0], index as usize);
        let end = start + row[3];
        let group = if row[1] == 0 {
            2
        } else {
            open += 1;
            usize::from(open > 117)
        };
        blocks.push(Input {
            b: symbols,
            start,
            end,
            group,
        });
        start = end;
    }
    assert_eq!((blocks.len(), open, start), (431, 233, expected.len()));
    assert!(rows.next().is_none());
    let mut arms = [Arm::default(), Arm::default()];
    for (a, arm) in arms.iter_mut().enumerate() {
        arm.run(a == 1, &mut blocks, k, Some(&expected));
    }
    eprintln!(
        "Both arms exact on 431 blocks, 233 selected, 0 retries, {} bytes",
        expected.len()
    );
    println!("round\tarm\ttrain_ns\theld_ns\tother_ns");
    for r in 0..15 {
        for a in [r % 2, 1 - r % 2] {
            let [train, held, other] = arms[a].run(a == 1, &mut blocks, k, None);
            println!("{r}\t{}\t{train}\t{held}\t{other}", ["control", "rank"][a]);
        }
    }
}
