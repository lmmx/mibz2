//! One arm per process. Constructor through EOF for readers, API return for a Vec.
#![forbid(unsafe_code)]

use mibz2::{decode_parallel, BzReader};
use std::fs::{File, OpenOptions};
use std::hint::black_box;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::Path;
use std::time::Instant;

#[cfg(feature = "instrument")]
use mibz2::probe;

#[derive(Debug, PartialEq, Eq)]
struct Span {
    bytes: usize,
    loans: usize,
    workers: usize,
    window: u64,
}

fn decode(
    data: &'static [u8],
    threads: usize,
    arm: &str,
    sink: &mut impl Write,
) -> io::Result<(Span, Option<Vec<u8>>)> {
    if arm == "paid-whole" {
        let v = decode_parallel(data, threads)?;
        return Ok((
            Span {
                bytes: v.len(),
                loans: 0,
                workers: 0,
                window: 0,
            },
            Some(v),
        ));
    }
    let streaming = arm == "paid-stream";
    let lend = arm.ends_with("-lend") || arm.contains('D');
    let mut reader = if streaming {
        BzReader::parallel(io::Cursor::new(data), threads)
    } else if threads == 10 {
        BzReader::parallel_in_memory(data, threads)
    } else {
        // Local engineering fixtures only. The physical cell must actually dispatch.
        BzReader::parallel_in_memory_as(data, threads, Some(threads - 1))
    };
    let (workers, window) = if streaming {
        let d = reader.parallel_decoder().expect("streaming reader");
        (d.threads(), d.window())
    } else {
        assert!(
            reader.parallel_decoder().is_none(),
            "did not select the pool"
        );
        (threads - 1, 4 * (threads - 1) as u64)
    };
    let mut span = Span {
        bytes: 0,
        loans: 0,
        workers,
        window,
    };
    if lend {
        loop {
            let block = reader.fill_buf()?;
            if block.is_empty() {
                break;
            }
            sink.write_all(black_box(block))?;
            let len = block.len();
            span.bytes += len;
            span.loans += 1;
            reader.consume(len);
        }
    } else {
        let mut buffer = vec![0; 4 << 20];
        loop {
            let size = reader.read(&mut buffer)?;
            if size == 0 {
                break;
            }
            sink.write_all(black_box(&buffer[..size]))?;
            span.bytes += size;
        }
    }
    Ok((span, None))
}

// Verify full bytes against a separately hashed libbzip2 reference. This
// checks both untimed passes without hashing a terabyte during the screen.
struct Compare {
    source: File,
    scratch: Box<[u8]>,
}

impl Write for Compare {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        for chunk in bytes.chunks(self.scratch.len()) {
            let buf = &mut self.scratch[..chunk.len()];
            self.source.read_exact(buf)?;
            if chunk != buf {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "wrong output bytes",
                ));
            }
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn verify(data: &'static [u8], threads: usize, arm: &str, path: &Path) -> io::Result<Span> {
    let mut sink = Compare {
        source: File::open(path)?,
        scratch: vec![0; 1 << 16].into_boxed_slice(),
    };
    let (span, vector) = decode(data, threads, arm, &mut sink)?;
    if let Some(bytes) = vector {
        sink.write_all(&bytes)?;
    }
    assert_eq!(sink.source.read(&mut [0])?, 0, "short output");
    Ok(span)
}

struct Perf(File, BufReader<File>);

impl Perf {
    fn open(args: &[String]) -> io::Result<Option<Self>> {
        if args.is_empty() {
            return Ok(None);
        }
        assert_eq!(args.len(), 4);
        assert_eq!(args[0], "--perf-ctl-fifo");
        assert_eq!(args[2], "--perf-ack-fifo");
        let open = |p: &str| OpenOptions::new().read(true).write(true).open(p);
        Ok(Some(Self(open(&args[1])?, BufReader::new(open(&args[3])?))))
    }

    fn signal(&mut self, state: &str) -> io::Result<()> {
        writeln!(self.0, "{state}")?;
        self.0.flush()?;
        let mut ack = String::new();
        self.1.read_line(&mut ack)?;
        assert_eq!(
            ack.trim_matches(|c: char| c == '\0' || c.is_ascii_whitespace()),
            "ack"
        );
        Ok(())
    }
}

fn main() -> io::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    #[cfg(not(feature = "instrument"))]
    if args.first().map(String::as_str) == Some("--stress") {
        return stress(&args[1..]);
    }
    let data: &'static [u8] = std::fs::read(&args[0])?.leak();
    let threads: usize = args[1].parse().unwrap();
    assert!((2..=10).contains(&threads));
    let (arm, index) = if args[2].len() == 64 {
        ("real-default", 2)
    } else {
        (args[2].as_str(), 3)
    };
    let expected = &args[index];
    assert!(expected.len() == 64 && expected.bytes().all(|b| b.is_ascii_hexdigit()));
    let mut perf = Perf::open(&args[index + 1..])?;
    #[cfg(feature = "instrument")]
    {
        assert!(
            arm == "none"
                || ((1..=2).contains(&arm.len()) && arm.chars().all(|x| "SCMERD".contains(x)))
        );
        probe::begin(0, arm);
    }
    #[cfg(feature = "wake")]
    assert!(matches!(arm, "wake-read" | "wake-lend"));
    #[cfg(not(any(feature = "instrument", feature = "wake")))]
    assert!(matches!(
        arm,
        "real-default" | "paid-lend" | "paid-stream" | "paid-whole"
    ));
    let reference = Path::new(&args[0]).with_file_name(format!("{expected}.raw"));
    let warm = verify(data, threads, arm, &reference)?;
    assert!(warm.bytes > 0);
    #[cfg(feature = "instrument")]
    let record = {
        let (record, _) = probe::finish(arm);
        probe::begin(1, arm);
        record
    };
    if let Some(p) = &mut perf {
        p.signal("enable")?;
    }
    let start = Instant::now();
    let timed = decode(data, threads, arm, &mut io::sink());
    let wall = start.elapsed().as_secs_f64();
    if let Some(p) = &mut perf {
        p.signal("disable")?;
    }
    let (span, vector) = timed?;
    assert_eq!(span, warm);
    assert_eq!(vector.is_some(), arm == "paid-whole");
    drop(black_box(vector));
    #[cfg(feature = "instrument")]
    let (observed, times) = {
        let observed = probe::finish(arm);
        probe::begin(2, arm);
        observed
    };
    let checked = verify(data, threads, arm, &reference)?;
    assert_eq!(checked, span);
    #[cfg(not(feature = "instrument"))]
    let extra = "";
    #[cfg(feature = "instrument")]
    let extra = {
        let (check, _) = probe::finish(arm);
        assert_eq!(check, observed);
        let o = &observed;
        assert_eq!(o.workers, span.workers);
        assert_eq!(o.window as u64, span.window);
        assert_eq!(o.stores, record.stores);
        assert_eq!(o.distinct, record.distinct);
        assert_eq!(o.blocks, record.blocks);
        assert_eq!(o.emitted_bytes, record.emitted_bytes);
        assert_eq!(
            span.loans as u64,
            if arm.contains('D') { o.blocks } else { 0 }
        );
        format!(
            concat!(
                r#","blocks":{},"stores":{:?},"distinct":{:?},"record_routes":{:?},"routes":{:?}"#,
                r#","real_smr":{:?},"replay_smr":{:?},"construction":{:?},"record_c":{:?}"#,
                r#","emitted_bytes":{},"edge_bytes":{},"phase_ns":{:?},"locks_scm":{:?}"#,
            ),
            o.blocks,
            o.stores,
            o.distinct,
            record.walks,
            o.walks,
            o.real,
            o.replay,
            o.construction,
            record.construction,
            o.emitted_bytes,
            o.edge_bytes,
            times,
            o.locks,
        )
    };
    println!(
        r#"{{"observed":"{arm}","requested_threads":{threads},"workers":{},"window":{},"loans":{},"wall":{wall},"out":{},"hash":"{expected}","termination":"success"{extra}}}"#,
        span.workers, span.window, span.loans, span.bytes
    );
    Ok(())
}

#[cfg(not(feature = "instrument"))]
fn stress(files: &[String]) -> io::Result<()> {
    type Outcome = (Vec<u8>, Option<(io::ErrorKind, String)>);
    fn drain<R: Read>(mut reader: BzReader<R>, size: usize) -> Outcome {
        let mut out = Vec::new();
        let mut buf = vec![0; size];
        loop {
            let result = if size == 0 {
                reader.fill_buf().map(|s| {
                    let n = s.len().min(8191);
                    out.extend_from_slice(&s[..n]);
                    n
                })
            } else {
                reader
                    .read(&mut buf)
                    .inspect(|&n| out.extend_from_slice(&buf[..n]))
            };
            match result {
                Ok(0) => return (out, None),
                Ok(n) if size == 0 => reader.consume(n),
                Ok(_) => (),
                Err(e) => return (out, Some((e.kind(), e.to_string()))),
            }
        }
    }
    let mut checked = 0;
    for path in files {
        let data: &'static [u8] = std::fs::read(path)?.leak();
        for workers in [1, 2, 9] {
            let pool = || BzReader::parallel_in_memory_as(data, workers + 1, Some(workers));
            for step in [0, 1, 8191, 1 << 20] {
                let must = drain(BzReader::parallel(io::Cursor::new(data), workers + 1), step);
                let got = drain(pool(), step);
                assert!(
                    got == must,
                    "different output or error: {path}, {workers}, {step}"
                );
                checked += 1;
            }
            for _ in 0..3 {
                drop(pool());
                let mut r = pool();
                let _ = r.fill_buf();
                drop(r);
            }
        }
    }
    println!("checked {checked} reader/error cases");
    Ok(())
}
