#![forbid(unsafe_code)]
#[path = "../island-loans-i9/cursor.rs"]
mod cursor;
mod fold;
#[path = "../island-loans-i9/lap.rs"]
mod lap;
mod layout;
mod priority;
#[path = "../island-loans-i9/tape.rs"]
mod tape;

use layout::{Pieces, Spelling};
use mibz2::{crc, Kernels};
use priority::{Partition, Storage};
use std::io::{self, BufRead, Write};
use std::sync::mpsc::sync_channel;
use std::time::{Duration, Instant};

const W: usize = 9;
const N: usize = 1724;
const BYTES: usize = 838800784;
const SUM: u64 = 2207528678264994632;

#[derive(Clone)]
struct Block {
    program: Spelling,
    order: Vec<u16>,
}

impl Block {
    fn build(parts: Pieces, l: &lap::Lap, crc: u32) -> Self {
        let program = parts.spelling(l, crc);
        let [order, _] = parts.order;
        Self { program, order }
    }
    fn visit<'a>(
        &'a self,
        buf: &'a [u8],
        ends: &'a [usize],
    ) -> impl Iterator<Item = &'a [u8]> + 'a {
        self.order.iter().map(move |&index| {
            let i = index as usize;
            &buf[ends[i]..ends[i + 1]]
        })
    }
}

fn openings() -> Vec<Vec<u32>> {
    let mut pairs = vec![Vec::new(); 431];
    for line in include_str!("openings.tsv").lines().skip(1) {
        let (i, rows) = line.split_once('\t').unwrap();
        let id: usize = i.parse().unwrap();
        assert!(pairs[id].is_empty());
        pairs[id] = rows.split(',').map(|s| s.parse().unwrap()).collect();
        assert_eq!(pairs[id].len(), 96);
    }
    assert_eq!(pairs.iter().filter(|v| !v.is_empty()).count(), 233);
    pairs
}

// The projection supplies only row pairs. Recover their text intervals
// and the actual order by granting the full marked lap before the timer.
fn withheld(b: &mibz2::block::Symbols, active: &[bool], raw: &[u8], pairs: &[u32]) -> Pieces {
    let mut starts = vec![b.orig_ptr];
    for &x in pairs {
        starts.extend([x, x + 1]);
    }
    starts.sort_unstable();
    let mut mark = vec![u16::MAX; raw.len()];
    for (i, &row) in starts.iter().enumerate() {
        assert_eq!(mark[row as usize], u16::MAX);
        mark[row as usize] = u16::try_from(i).unwrap();
    }
    let mut bounds = Vec::new();
    let mut order = Vec::new();
    for (i, (row, _)) in priority::path(b, active, raw).into_iter().enumerate() {
        let id = mark[row as usize];
        if id != u16::MAX {
            mark[row as usize] = u16::MAX;
            order.push(id);
            bounds.push(i);
        }
    }
    assert_eq!(order.len(), starts.len());
    assert_eq!(bounds[0], 0);
    bounds.push(raw.len());
    let mut spans = vec![0..0; order.len()];
    for (k, &id) in order.iter().enumerate() {
        spans[id as usize] = bounds[k]..bounds[k + 1];
    }
    Pieces {
        spans,
        order: [order, Vec::new()],
    }
}

fn prepare(data: &[u8]) -> [Vec<Block>; 4] {
    let k = Kernels::detect();
    assert_ne!(k, k.restrict(true, false), "need accelerated CRC");
    let choices = openings();
    let (mut short, mut mass, mut lookups) = (0, 0, 0);
    let (mut buf, mut offsets) = (Vec::new(), Vec::new());
    let mut sums = priority::Totals::default();
    let mut sets: [Vec<Block>; 4] = std::array::from_fn(|_| Vec::new());
    let count = std::cell::Cell::new(0);
    let mut ends = Vec::new();
    let mut max = 0;
    priority::scan(
        data,
        |b, active| {
            let id = count.get();
            let l = lap::Lap::new(b);
            let wit = withheld(b, active, &l.bytes, &choices[id]);
            if !choices[id].is_empty() {
                for span in &wit.spans {
                    if span.len() < 32 {
                        short += 1;
                        mass += span.len();
                    }
                }
            }
            let d = Partition::select(b, active, &l.bytes, &mut sums);
            for (j, storage) in [Storage::Natural, Storage::Stable, Storage::Row]
                .into_iter()
                .enumerate()
            {
                let layout = d.layout(storage);
                max = max.max(layout.spans.len());
                sets[j].push(Block::build(layout, &l, b.crc));
            }
            let wide = Block::build(wit, &l, b.crc);
            wide.program.render(&mut buf, &mut offsets);
            for part in wide.visit(&buf, &offsets) {
                let n = part.len();
                lookups += n - 64 * (n / 64).saturating_sub(1);
            }
            sets[3].push(wide);
            count.set(id + 1);
        },
        |crc| ends.push((count.get(), crc)),
    );
    let census = format!("blocks={} max_pieces={max} {sums:?}", count.get());
    assert_eq!(census, include_str!("census.txt").lines().next().unwrap());
    assert_eq!(ends.len(), 12);
    eprintln!("{census}");
    assert_eq!((short, mass), (4136, 49260));
    eprintln!("withheld short={short} mass={mass} table={lookups}");
    for (j, set) in sets.iter_mut().enumerate() {
        for &(n, crc) in &ends {
            set[n - 1].program.tape.end = Some(crc);
        }
        let n = set.len();
        for _ in 1..4 {
            set.extend_from_within(..n);
        }
        assert_eq!(set.len(), N);
        assert_eq!(
            set.iter().map(|b| b.program.tape.n).sum::<usize>(),
            838826228
        );
        let pieces = set.iter().map(|b| b.order.len()).sum::<usize>();
        assert_eq!(
            pieces,
            if j == 3 {
                4 * (44969 + 198)
            } else {
                4 * 3992660
            }
        );
        let pool = set.iter().map(|b| b.program.tape.pool.len()).sum::<usize>();
        let ops = set.iter().map(|b| b.program.tape.ops.len()).sum::<usize>();
        let stops = set
            .iter()
            .map(|b| b.program.cursor.stops.len())
            .sum::<usize>();
        assert_eq!(stops, 4 * 12029);
        let payload = pool + 4 * ops + 12 * stops + 6 * pieces;
        eprintln!("supply={j} pieces={pieces} pool={pool} ops={ops} stops={stops} bytes={payload}");
    }
    sets
}

#[derive(Clone, Copy)]
struct Mode {
    arm: char,
    supply: usize,
    gather: bool,
    crc_parts: bool,
    fold_parts: bool,
}

impl Mode {
    fn new(arm: char) -> Self {
        let supply = match arm {
            'E' | 'K' | 'U' | 'F' => 0, // natural order, split neither, CRC, fold, or both
            'S' | 'T' => 1,             // early, late, both stable
            'R' | 'G' => 2,             // early in row order, late stable
            'W' | 'J' => 3,             // withheld switches in row order
            _ => panic!("unknown arm"),
        };
        Self {
            arm,
            supply,
            gather: "TGJ".contains(arm),
            crc_parts: "KFSRW".contains(arm),
            fold_parts: "UFSRW".contains(arm),
        }
    }
}

#[derive(Default)]
struct Loan {
    buf: Vec<u8>,
    ends: Vec<usize>,
}

impl Loan {
    fn produce(&mut self, b: &Block, mode: Mode, tmp: &mut Vec<u8>, k: Kernels) -> Duration {
        // No logical permutation is an argument to the spelling step.
        if mode.gather {
            b.program.render(tmp, &mut self.ends);
            self.buf.clear();
            self.buf.reserve(tmp.len());
            for part in b.visit(tmp, &self.ends) {
                self.buf.extend_from_slice(part);
            }
        } else {
            b.program.render(&mut self.buf, &mut self.ends);
        }
        let verify = Instant::now();
        let checksum = if mode.crc_parts {
            !b.visit(&self.buf, &self.ends)
                .fold(!0u32, |s, x| crc::update_with(s, x, k))
        } else {
            crc::crc32(&self.buf, k)
        };
        assert_eq!(checksum, b.program.tape.crc);
        verify.elapsed()
    }

    fn consume(&self, b: &Block, split: bool, check: Option<&[u8]>) -> u64 {
        let mut sum = fold::Fold::default();
        let mut pos = 0;
        let mut accept = |bytes: &[u8]| {
            if let Some(raw) = check {
                assert!(bytes == &raw[pos..pos + bytes.len()], "ordered parity");
                pos += bytes.len();
            }
            sum.feed(std::hint::black_box(bytes));
        };
        if split {
            for bytes in b.visit(&self.buf, &self.ends) {
                accept(bytes);
            }
        } else {
            accept(&self.buf);
        }
        if let Some(expected) = check {
            assert_eq!(pos, expected.len());
        }
        sum.finish()
    }
}

#[derive(Default)]
struct Buffers {
    loans: [Loan; 2],
    tmp: Vec<u8>,
    costs: [Duration; 3],
}

fn run(mode: Mode, data: &[Block], arena: &mut [Buffers], check: Option<&[u8]>) -> String {
    let start = Instant::now();
    let k = Kernels::detect();
    let mut wait = Duration::ZERO;
    let mut read = Duration::ZERO;
    let (mut size, mut sum, mut combined, mut ends) = (0usize, 0u64, 0u32, 0);
    std::thread::scope(|scope| {
        let mut channels = Vec::new();
        for (id, buffers) in arena.iter_mut().enumerate() {
            let (give, take) = sync_channel(2);
            let (send, recv) = sync_channel(2);
            for loan in &mut buffers.loans {
                give.send(std::mem::take(loan)).unwrap();
            }
            channels.push((give, recv));
            scope.spawn(move || {
                let mut costs = [Duration::ZERO; 3];
                for block in data.iter().skip(id).step_by(W) {
                    let start = Instant::now();
                    let mut buf = take.recv().unwrap();
                    let got = Instant::now();
                    costs[0] += got - start;
                    costs[2] += buf.produce(block, mode, &mut buffers.tmp, k);
                    costs[1] += got.elapsed();
                    send.send(buf).unwrap();
                }
                buffers.costs = costs;
                buffers.loans = [take.recv().unwrap(), take.recv().unwrap()];
            });
        }
        for (i, b) in data.iter().enumerate() {
            let (give, recv) = &channels[i % W];
            let before = Instant::now();
            let buf = recv.recv().unwrap();
            wait += before.elapsed();
            let n = buf.buf.len();
            let reference = check.map(|raw| {
                let offset = size % raw.len();
                &raw[offset..offset + n]
            });
            let before = Instant::now();
            sum = sum.wrapping_add(buf.consume(b, mode.fold_parts, reference));
            read += before.elapsed();
            size += n;
            combined = combined.rotate_left(1) ^ b.program.tape.crc;
            if let Some(crc) = b.program.tape.end {
                assert_eq!(combined, crc);
                combined = 0;
                ends += 1;
            }
            give.send(buf).unwrap();
        }
    });
    let ns = start.elapsed().as_nanos();
    assert_eq!((size, sum, combined, ends), (BYTES, SUM, 0, 48));
    let out: usize = arena
        .iter()
        .flat_map(|a| &a.loans)
        .map(|b| b.buf.capacity())
        .sum();
    let offsets: usize = arena
        .iter()
        .flat_map(|a| &a.loans)
        .map(|b| 8 * b.ends.capacity())
        .sum();
    let scratch: usize = arena.iter().map(|a| a.tmp.capacity()).sum();
    let [credit, work, verify] =
        [0, 1, 2].map(|i| arena.iter().map(|b| b.costs[i].as_nanos()).sum::<u128>());
    format!(
        "{} {ns} {} {size} {sum} {ends} {out} {offsets} {scratch} {} {credit} {work} {verify}",
        mode.arm,
        wait.as_nanos(),
        read.as_nanos()
    )
}

fn main() {
    let mut args = std::env::args().skip(1);
    let data = std::fs::read(args.next().unwrap()).unwrap();
    let raw = std::fs::read(args.next().unwrap()).unwrap();
    assert_eq!(raw.len() * 4, BYTES);
    let inputs = prepare(&data);
    let arms = "EKUFSTRGWJ";
    let mut arenas: Vec<_> = arms
        .chars()
        .map(|_| (0..W).map(|_| Buffers::default()).collect::<Vec<_>>())
        .collect();
    let mut go = |arm, reference: Option<&[u8]>| {
        let mode = Mode::new(arm);
        let i = arms.find(arm).unwrap();
        run(mode, &inputs[mode.supply], &mut arenas[i], reference)
    };
    for arm in arms.chars() {
        go(arm, Some(&raw));
    }
    for arm in arms.chars() {
        go(arm, None);
    }
    println!("verified");
    io::stdout().flush().unwrap();
    for line in io::stdin().lock().lines() {
        for arm in line.unwrap().chars() {
            println!("{}", go(arm, None));
        }
        io::stdout().flush().unwrap();
    }
}
