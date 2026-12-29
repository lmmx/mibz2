use std::{io::Read, time::Instant};

// Linux procfs. CPU is in CLK_TCK (record getconf CLK_TCK with the panel).
fn counters() -> (u64, u64) {
    let stat = std::fs::read_to_string("/proc/self/stat").unwrap();
    let words: Vec<_> = stat
        .rsplit_once(')')
        .unwrap()
        .1
        .split_whitespace()
        .collect();
    let field = |i: usize| words[i - 3].parse::<u64>().unwrap();
    (field(14) + field(15), field(10))
}
fn main() {
    let a: Vec<_> = std::env::args().collect();
    let input = std::fs::read(&a[1]).unwrap();
    let workers: usize = a[2].parse().unwrap();
    let (cpu, faults) = counters();
    let start = Instant::now();
    let mut buf = Vec::with_capacity(a[3].parse::<usize>().unwrap() + 1);
    let mut r = if workers == 0 {
        mibz2::BzReader::new(std::io::Cursor::new(input))
    } else {
        mibz2::BzReader::parallel(std::io::Cursor::new(input), workers)
    };
    let n = r.parallel_decoder().map_or(0, |d| d.threads());
    let status = r.read_to_end(&mut buf);
    drop(r);
    let ns = start.elapsed().as_nanos();
    let (end_cpu, end_faults) = counters();
    let stat = std::fs::read_to_string("/proc/self/status").unwrap();
    let rss = stat
        .lines()
        .find_map(|l| l.strip_prefix("VmHWM:"))
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap();
    let expected = std::fs::read(&a[4]).unwrap();
    assert!(buf == expected);
    status.unwrap();
    println!(
        "{} {} {} {} {} {}",
        ns,
        n,
        buf.len(),
        end_cpu - cpu,
        end_faults - faults,
        rss
    );
}
