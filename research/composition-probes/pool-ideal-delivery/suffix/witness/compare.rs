//! Untimed suffix-equivalence check for the isolated decoder copies.
#![forbid(unsafe_code)]

use mibz2::BzReader;
use std::fs::File;
use std::io::{BufRead, BufWriter, Read, Write};

fn main() -> std::io::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let data = std::fs::read(&args[0])?;
    let mut decoder = BzReader::parallel_in_memory_as(data, 3, Some(2));
    let mut reference = File::open(&args[1])?;
    let mut buffer = vec![0; 1 << 16];
    let mut loans = 0;
    loop {
        let slice = decoder.fill_buf()?;
        if slice.is_empty() {
            break;
        }
        for chunk in slice.chunks(buffer.len()) {
            let buf = &mut buffer[..chunk.len()];
            reference.read_exact(buf)?;
            assert_eq!(chunk, buf);
        }
        loans += 1;
        let len = slice.len();
        decoder.consume(len);
    }
    assert_eq!(loans, 431);
    assert_eq!(reference.read(&mut [0])?, 0);
    let mut records = mibz2::SUFFIX_RECORDS.lock().unwrap();
    // Results can complete out of order. Preserve within-block code order
    // and compare multisets of full suffixes across the two processes.
    records.sort_unstable();
    let mut file = BufWriter::new(File::create_new(&args[2])?);
    for words in records.iter() {
        file.write_all(&u32::try_from(words.len()).unwrap().to_le_bytes())?;
        for word in words {
            file.write_all(&word.to_le_bytes())?;
        }
    }
    file.flush()
}
