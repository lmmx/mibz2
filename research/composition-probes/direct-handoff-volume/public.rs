//! The linked library has no instrumentation. Use the library's machine
//! fixture solely to select public routes on the correctness host.
#![forbid(unsafe_code)]
use mibz2::parallel::{self, Machine};
use mibz2::placed::contiguous::decode_direct_within;
use std::io::{BufReader, Read, Write};
use std::path::Path;

fn verify(data: &[u8], file: &Path) {
    let mut f = std::fs::File::open(file).unwrap();
    assert_eq!(f.metadata().unwrap().len(), data.len() as u64);
    let mut buf = [0u8; 65536];
    let mut at = 0;
    for chunk in data.chunks(buf.len()) {
        let wanted = &mut buf[..chunk.len()];
        f.read_exact(wanted).unwrap();
        if let Some(i) = chunk.iter().zip(wanted).position(|(a, b)| a != b) {
            panic!("first different byte at {}", at + i);
        }
        at += chunk.len();
    }
}

fn valid(input: &Path, raw: &Path, modes: &[String]) {
    let d = std::fs::read(input).unwrap();
    let len = std::fs::metadata(raw).unwrap().len() as usize;
    for m in modes {
        let machine = Machine::of(10, 2, 20 << 20);
        let (output, path) = parallel::with_machine(machine.clone(), || match m.as_str() {
            "force" | "grow" | "limit" => {
                let workers = 4;
                let (reserve, limit) = match m.as_str() {
                    "grow" => (4096, usize::MAX),
                    "limit" => (4096, len.saturating_sub(1)),
                    _ => (usize::MAX, usize::MAX),
                };
                let (v, refused) = decode_direct_within(&d, workers, reserve, limit).unwrap();
                assert_eq!(refused, m == "limit");
                (v, if refused { "refused" } else { "forced" })
            }
            "host" => (mibz2::decode_parallel(&d, 10).unwrap(), "host"),
            _ => {
                let t = m.parse().unwrap();
                let workers = parallel::whole_output_workers(t, mibz2::Kernels::detect(), &machine);
                assert_eq!(workers, (t >= 10).then_some(10));
                let v = mibz2::decode_parallel(&d, t).unwrap();
                (v, if t < 10 { "shaped" } else { "eligible" })
            }
        });
        verify(&output, raw);
        println!(
            "{} {m} {path} {}",
            input.file_name().unwrap().to_str().unwrap(),
            output.len()
        );
    }
}

/// The same byte-framed mutation stream drives both binaries. The result
/// is another byte stream. Successful results are compared in full too.
fn mutants(input: &Path, report: &Path) {
    let mut f = BufReader::new(std::fs::File::open(input).unwrap());
    let mut report = std::io::BufWriter::new(
        std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(report)
            .unwrap(),
    );
    let mut buf = Vec::new();
    let mut length = [0u8; 4];
    let mut i = 0;
    while f.read(&mut length[..1]).unwrap() == 1 {
        f.read_exact(&mut length[1..]).unwrap();
        let n = u32::from_le_bytes(length) as usize;
        assert!(n <= 2 << 20);
        buf.resize(n, 0);
        f.read_exact(&mut buf).unwrap();
        let result = parallel::with_machine(Machine::of(10, 2, 20 << 20), || {
            mibz2::decode_parallel(&buf, 10)
        });
        match result {
            Ok(v) => {
                println!("{i} ok {}", v.len());
                report.write_all(&(v.len() as u64).to_le_bytes()).unwrap();
                report.write_all(&v).unwrap();
            }
            Err(e) => println!("{i} error {:?} {:?} {:?}", e.kind, e.block, e.bit),
        }
        i += 1;
    }
    report.flush().unwrap();
    assert!(i > 0);
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let a = Path::new(&args[2]);
    let b = Path::new(&args[3]);
    match args[1].as_str() {
        "mutants" => mutants(a, b),
        "valid" => valid(a, b, &args[4..]),
        other => panic!("unexpected mode {other}"),
    }
}
