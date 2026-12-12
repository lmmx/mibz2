#![forbid(unsafe_code)]
use mibz2::{
    scan_oracle as scan,
    trace::{self, Kind},
    BzReader, Kernels,
};
use std::{
    fs,
    io::{BufRead, Cursor, Write},
    sync::Arc,
    time::Instant,
};

fn pass(
    data: Arc<[u8]>,
    cell: &str,
    mode: scan::Mode,
    raw: Option<&[u8]>,
    smoke: bool,
) -> [usize; 4] {
    scan::set_mode(mode);
    let tour = cell.ends_with('T');
    mibz2::configure(tour);
    let input = Cursor::new(data);
    let mut rdr = if smoke {
        BzReader::parallel_workers(input, 8, 32, Kernels::detect(), true)
    } else {
        BzReader::parallel(input, 10)
    };
    let dec = rdr.parallel_decoder().unwrap();
    assert_eq!((dec.threads(), dec.is_lazy(), dec.window()), (8, true, 32));
    let (mut n, mut b, mut sum) = (0usize, 0u64, 0u64);
    loop {
        trace::mark(Kind::Request, b);
        let x = std::hint::black_box(rdr.fill_buf().unwrap());
        if x.is_empty() {
            break;
        }
        trace::mark(Kind::FoldStart, b);
        if let Some(r) = raw {
            let i = n % r.len();
            assert!(x == &r[i..i + x.len()]);
        }
        let mut words = x.chunks_exact(8);
        for w in &mut words {
            sum = sum.wrapping_add(u64::from_le_bytes(w.try_into().unwrap()));
        }
        for &v in words.remainder() {
            sum = sum.wrapping_add(v as u64);
        }
        trace::mark(Kind::FoldEnd, b);
        n += x.len();
        b += 1;
        let len = x.len();
        rdr.consume(len);
    }
    drop(rdr);
    trace::mark(Kind::Return, b);
    assert_eq!((n, b, sum), (838800784, 1724, 2207528678264994632));
    assert_eq!(
        (scan::take_scanned(), scan::take_replayed()),
        if mode == scan::Mode::Replay {
            (0, 1724)
        } else {
            (1724, 0)
        }
    );
    let stats = mibz2::stats();
    let [calls, tours, visits, capacity] = stats;
    assert_eq!(calls, 932);
    assert_eq!(
        (tours, visits, capacity > 0),
        if tour {
            (932, 106270324, true)
        } else {
            (0, 0, false)
        }
    );
    stats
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
    let a: Vec<_> = std::env::args().collect();
    let cell = &a[1];
    let smoke = a[3] == "smoke";
    let data: Arc<[u8]> = Arc::from(fs::read(&a[2]).unwrap().repeat(4));
    let raw = (a[4] != "-").then(|| fs::read(&a[4]).unwrap());
    let mode = if cell.starts_with('R') {
        scan::Mode::Replay
    } else {
        scan::Mode::Scan
    };
    scan::clear_store();
    pass(data.clone(), cell, scan::Mode::Record, None, smoke);
    let (blocks, distinct, store, conflicts, missing) = scan::store_size();
    assert_eq!((blocks, conflicts, missing), (1724, 0, 0));
    pass(data.clone(), cell, mode, None, smoke);
    if a[5] == "counter" {
        println!("ready");
        std::io::stdout().flush().unwrap();
        let mut line = String::new();
        std::io::stdin().read_line(&mut line).unwrap();
        assert_eq!(line.trim(), "go");
        for _ in 0..6 {
            pass(data.clone(), cell, mode, None, smoke);
        }
        println!("complete");
        std::io::stdout().flush().unwrap();
        line.clear();
        std::io::stdin().read_line(&mut line).unwrap();
        return;
    }
    if a[5] != "-" {
        trace::set_level(2);
    }
    let before = cpu();
    let start = Instant::now();
    let [calls, tours, visits, capacity] = pass(data, cell, mode, raw.as_deref(), smoke);
    let ns = start.elapsed().as_nanos();
    let ticks = cpu() - before;
    let hwm = peak();
    println!("{cell} {ns} {ticks} {hwm} {calls} {tours} {visits} {capacity} {distinct} {store}");
    if a[5] != "-" {
        let mut file = std::io::BufWriter::new(fs::File::create_new(&a[5]).unwrap());
        for t in trace::take() {
            for m in t.marks {
                writeln!(
                    file,
                    "{} {:?} {} {} {} {}",
                    t.name, m.kind, m.place, m.ns, m.cpu_ns, m.wait_ns
                )
                .unwrap();
            }
        }
        file.flush().unwrap();
    }
}
