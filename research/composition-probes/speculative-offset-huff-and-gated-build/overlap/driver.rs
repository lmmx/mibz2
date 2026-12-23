// Appended to the isolated lib.rs in both paid arms.
mod comparison {
    use super::*;
    use block::{read_item_compact_with_scratch, CompactItem, ScanScratch, SymBuf};
    use rustix::time::{clock_gettime, ClockId};
    use std::hint::black_box;
    use std::io::{BufWriter, Write};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Instant;

    pub(crate) static CAPACITY: AtomicUsize = AtomicUsize::new(0);
    pub(crate) static WORKERS: AtomicUsize = AtomicUsize::new(0);

    fn ns(id: ClockId) -> u64 {
        let t = clock_gettime(id);
        t.tv_sec as u64 * 1_000_000_000 + t.tv_nsec as u64
    }

    fn faults() -> (u64, u64) {
        // /proc/self/stat fields 10 and 12 after comm, which can contain spaces.
        let stat = std::fs::read_to_string("/proc/self/stat").unwrap();
        let mut fields = stat.rsplit_once(')').unwrap().1.split_whitespace();
        (
            fields.nth(7).unwrap().parse().unwrap(),
            fields.nth(1).unwrap().parse().unwrap(),
        )
    }

    fn measure<T>(f: impl FnOnce() -> T) -> T {
        let before = faults();
        let thread = ns(ClockId::ThreadCPUTime);
        let cpu = ns(ClockId::ProcessCPUTime);
        let time = Instant::now();
        let result = black_box(f());
        let elapsed = time.elapsed().as_nanos();
        let cpu = ns(ClockId::ProcessCPUTime) - cpu;
        let thread = ns(ClockId::ThreadCPUTime) - thread;
        let after = faults();
        let status = std::fs::read_to_string("/proc/self/status").unwrap();
        let hwm = status
            .lines()
            .find_map(|l| l.strip_prefix("VmHWM:"))
            .unwrap()
            .split_whitespace()
            .next()
            .unwrap();
        print!(
            "{elapsed},{cpu},{thread},{hwm},{},{},{},{},{},",
            after.0 - before.0,
            after.1 - before.1,
            CAPACITY.load(Ordering::Relaxed),
            WORKERS.load(Ordering::Relaxed),
            std::mem::size_of::<huff::Huff>()
        );
        result
    }

    #[derive(Clone, Copy, Default, Debug, PartialEq)]
    struct Position {
        bit: u64,
        level: u32,
        blocks: usize,
        symbols: usize,
    }

    // A split supplies its first position only. Discovery of every
    // subsequent header and all per-block table building are timed.
    #[inline(never)]
    fn walk<const DUMP: bool>(data: &[u8], mut p: Position, end: usize) -> Position {
        let mut scratch = ScanScratch::default();
        let mut br = bits::Bits::at(data, p.bit);
        let mut buf = SymBuf::default();
        let mut out = if DUMP {
            Some(BufWriter::new(std::io::stdout().lock()))
        } else {
            None
        };
        while p.blocks < end {
            if p.level == 0 {
                let from = br.bit_pos().div_ceil(8) as usize;
                if from == data.len() {
                    break;
                }
                assert_eq!(&data[from..from + 3], b"BZh");
                p.level = (data[from + 3] - b'0') as u32;
                br = bits::Bits::at(data, 8 * (from + 4) as u64);
            }
            let first = br.bit_pos();
            let pair = read_item_compact_with_scratch(&mut br, p.level, buf, &mut scratch).unwrap();
            assert!(!br.overran());
            if let Some(w) = &mut out {
                w.write_all(&first.to_le_bytes()).unwrap();
                w.write_all(&br.bit_pos().to_le_bytes()).unwrap();
            }
            match pair {
                (CompactItem::End(crc), Some(reuse)) => {
                    if let Some(w) = &mut out {
                        w.write_all(b"E").unwrap();
                        w.write_all(&crc.to_le_bytes()).unwrap();
                    }
                    p.level = 0;
                    buf = reuse;
                }
                (CompactItem::Block(b), None) => {
                    buf = b.syms;
                    if let Some(w) = &mut out {
                        w.write_all(b"B").unwrap();
                        w.write_all(&b.crc.to_le_bytes()).unwrap();
                        w.write_all(&b.orig_ptr.to_le_bytes()).unwrap();
                        w.write_all(&b.eob.to_le_bytes()).unwrap();
                        w.write_all(&b.seq_to_unseq).unwrap();
                        w.write_all(&(buf.bytes.len() as u32).to_le_bytes())
                            .unwrap();
                        w.write_all(&buf.bytes).unwrap();
                        w.write_all(&(buf.pos256.len() as u32).to_le_bytes())
                            .unwrap();
                        for &i in &buf.pos256 {
                            w.write_all(&i.to_le_bytes()).unwrap();
                        }
                    }
                    black_box(&buf);
                    p.blocks += 1;
                    p.symbols += buf.bytes.len();
                }
                _ => unreachable!(),
            }
        }
        if let Some(w) = &mut out {
            w.flush().unwrap();
        }
        p.bit = br.bit_pos();
        p
    }

    fn checksum(data: &[u8]) -> u64 {
        let mut acc = 0u64;
        let mut words = data.chunks_exact(8);
        for w in words.by_ref() {
            acc = acc.wrapping_add(u64::from_le_bytes(w.try_into().unwrap()));
        }
        let mut tail = [0u8; 8];
        let last = words.remainder();
        tail[..last.len()].copy_from_slice(last);
        acc.wrapping_add(u64::from_le_bytes(tail))
    }

    pub(crate) fn run() {
        let argv: Vec<_> = std::env::args().collect();
        let op = &argv[1][..];
        let data = std::fs::read(&argv[2]).unwrap();
        match op {
            "compact" => {
                let p = walk::<true>(&data, Position::default(), usize::MAX);
                eprintln!("{},{}", p.blocks, p.symbols);
            }
            "scan" => {
                let start = argv[3].parse().unwrap();
                let end = argv[4].parse().unwrap();
                let p = if start == 0 {
                    Position::default()
                } else {
                    walk::<false>(&data, Position::default(), start)
                };
                let warm = walk::<false>(&data, p, end);
                let measured = measure(|| walk::<false>(&data, p, end));
                assert_eq!(warm, measured);
                println!(
                    "{},{},{}",
                    measured.symbols - p.symbols,
                    measured.blocks - p.blocks,
                    measured.bit
                );
            }
            _ => parallel::with_machine(parallel::Machine::service_target(), || {
                assert_eq!(parallel::pool_workers_here(10, Kernels::detect()), Some(9));
                match op {
                    "api" => {
                        let result = measure(|| decode_parallel(&data, 10).unwrap());
                        println!(
                            "{},{},{}",
                            result.len(),
                            result.capacity(),
                            checksum(&result)
                        );
                    }
                    "emit" => {
                        let out = decode_parallel(&data, 10).unwrap();
                        eprintln!(
                            "{},{},{},{},{}",
                            CAPACITY.load(Ordering::Relaxed),
                            WORKERS.load(Ordering::Relaxed),
                            out.len(),
                            out.capacity(),
                            checksum(&out)
                        );
                        std::io::stdout().lock().write_all(&out).unwrap();
                    }
                    "bad" => {
                        let result = decode_parallel(&data, 10);
                        match result {
                            Ok(out) => println!("ok {} {}", out.len(), checksum(&out)),
                            Err(e) => println!("{e:?}"),
                        }
                    }
                    _ => panic!("unknown operation"),
                }
            }),
        }
    }
}

fn main() {
    comparison::run();
}
