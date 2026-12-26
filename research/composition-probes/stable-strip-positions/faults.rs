//! Differential runner. Each response is a length and status plus every byte or the full Error.
#![forbid(unsafe_code)]

use std::io::{Read, Write};

fn main() {
    let mut input =
        std::io::BufReader::new(std::fs::File::open(std::env::args().nth(1).unwrap()).unwrap());
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    let mut length = [0u8; 4];
    input.read_exact(&mut length).unwrap();
    let workers = 10;
    let machine = mibz2::parallel::Machine::of(workers, 2, 20 << 20);
    for _ in 0..u32::from_le_bytes(length) {
        input.read_exact(&mut length).unwrap();
        let mut data = vec![0u8; u32::from_le_bytes(length) as usize];
        input.read_exact(&mut data).unwrap();
        let answer = mibz2::parallel::with_machine(machine.clone(), || {
            mibz2::parallel::with_general_from(2, || mibz2::decode_parallel(&data, workers))
        });
        let (tag, bytes) = match answer {
            Ok(v) => (1u8, v),
            Err(e) => (0u8, format!("{e:?}").into_bytes()),
        };
        out.write_all(&[tag]).unwrap();
        out.write_all(&u32::try_from(bytes.len()).unwrap().to_le_bytes())
            .unwrap();
        out.write_all(&bytes).unwrap();
    }
    assert_eq!(input.read(&mut length).unwrap(), 0);
    out.flush().unwrap();
}
