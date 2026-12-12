#![forbid(unsafe_code)]
use mibz2::{BzReader, Kernels};
use std::io::{self, Cursor, Read, Write};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let file = std::fs::read(&args[1]).unwrap();
    let workers = args[2].parse::<usize>().unwrap();
    let mut rest = &file[..];
    let mut sink = io::stdout().lock();
    let k = Kernels::detect();
    while !rest.is_empty() {
        let n = u32::from_le_bytes(rest[..4].try_into().unwrap()) as usize;
        let reader = || {
            BzReader::parallel_workers(
                Cursor::new(rest[4..4 + n].to_vec()),
                workers,
                4 * workers,
                k,
                true,
            )
        };
        if args.len() > 3 {
            for len in [0, 1, 8192, 899999, 900000, 3_600_000] {
                let mut buf = vec![0; len];
                reader().read_exact(&mut buf).unwrap();
            }
            return;
        }
        let mut bytes = Vec::new();
        let result = reader().read_to_end(&mut bytes);
        let status = format!("{result:?}");
        for part in [status.as_bytes(), &bytes] {
            sink.write_all(&(part.len() as u64).to_le_bytes()).unwrap();
            sink.write_all(part).unwrap();
        }
        rest = &rest[4 + n..];
    }
}
