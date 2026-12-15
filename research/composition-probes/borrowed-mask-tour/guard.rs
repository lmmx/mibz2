#![forbid(unsafe_code)]
// The sentinel-tour fixture stream. Preserve complete errors and decoded bytes.
use mibz2::{bwt::OpenCells, decode_with, BzReader, Kernels};
use std::io::{Cursor, Read, Write};

fn main() {
    let mut input = std::io::stdin().lock();
    let mut output = std::io::stdout().lock();
    let mut header = [0; 4];
    while input.read_exact(&mut header).is_ok() {
        let mut data = vec![0; u32::from_le_bytes(header) as usize];
        input.read_exact(&mut data).unwrap();
        let k = Kernels::detect();
        let mut rdr = BzReader::parallel_workers(Cursor::new(data.clone()), 2, 8, k, true);
        let mut buf = Vec::new();
        let parallel = rdr.read_to_end(&mut buf).map(|_| buf).map_err(|e| format!("{e:?}"));
        for result in [
            mibz2::decode(&data).map_err(|e| format!("{e:?}")),
            decode_with::<OpenCells>(&data,k).map_err(|e| format!("{e:?}")),
            mibz2::decode_parallel(&data,3).map_err(|e| format!("{e:?}")),
            mibz2::pooled::decode_pooled(&data,3).map_err(|e| format!("{e:?}")),
            parallel,
        ] {
            let (tag,bytes) = match result {
                Ok(v) => (b'O', v),
                Err(e) => (b'E', e.into_bytes())
            };
            output.write_all(&[tag]).unwrap();
            output.write_all(&(bytes.len() as u32).to_le_bytes()).unwrap();
            output.write_all(&bytes).unwrap();
        }
    }
}
