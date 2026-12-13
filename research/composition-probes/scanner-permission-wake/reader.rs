#![forbid(unsafe_code)]
use mibz2::{BzReader, Kernels};
use std::io::{self, Cursor, Read, Write};

fn main() {
    let file = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let mut rest = &file[..];
    let mut sink = io::stdout().lock();
    let k = Kernels::detect();
    while !rest.is_empty() {
        let n = u32::from_le_bytes(rest[..4].try_into().unwrap()) as usize;
        let mut bytes = Vec::new();
        let result =
            BzReader::parallel_workers(Cursor::new(rest[4..4 + n].to_vec()), 8, 32, k, true)
                .read_to_end(&mut bytes);
        let status = format!("{result:?}");
        for part in [status.as_bytes(), &bytes] {
            sink.write_all(&(part.len() as u64).to_le_bytes()).unwrap();
            sink.write_all(part).unwrap();
        }
        rest = &rest[4 + n..];
    }
}
