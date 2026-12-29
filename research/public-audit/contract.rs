use mibz2::*;
use std::io::{BufRead, Read};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let data = std::fs::read("file.bz2")?;
    let raw = std::fs::read("raw")?;
    assert_eq!(decode(&data)?, raw);
    assert_eq!(decode_with::<bwt::Plain>(&data, Kernels::scalar())?, raw);
    assert_eq!(
        decode_with::<bwt::Segmented>(&data, Kernels::detect())?,
        raw
    );
    assert_eq!(
        decode_with::<bwt::OpenCells>(&data, Kernels::detect())?,
        raw
    );
    for t in [1, 2, 4, 10] {
        assert_eq!(decode_parallel(&data, t)?, raw);
        let mut r = BzReader::parallel_in_memory(data.clone(), t);
        let mut out = Vec::new();
        loop {
            let block = r.fill_buf()?;
            if block.is_empty() {
                break;
            }
            let n = block.len();
            out.extend_from_slice(block);
            r.consume(n);
        }
        assert_eq!(out, raw);
        let dec = StreamDecoder::new(t, 4 * t, Kernels::detect());
        dec.write(data.clone()).unwrap();
        dec.close();
        out.clear();
        while let Some(g) = dec.next_block()? {
            out.extend_from_slice(&g)
        }
        assert_eq!(out, raw);
        println!("t={t} window={} whole, loan, push OK", dec.window());
    }
    let spans = scan(&data).collect::<Result<Vec<_>, _>>()?;
    let mut out = vec![99];
    for s in &spans {
        let range = decode_blocks(
            &data,
            s.start_bit,
            s.end_bit,
            s.level,
            Kernels::detect(),
            &mut out,
        )?;
        assert_eq!(range.blocks, vec![(s.start_bit, s.end_bit, s.crc)]);
    }
    assert_eq!(out[1..], raw);
    println!(
        "{} spans appended across {} streams",
        spans.len(),
        spans.last().unwrap().stream + 1
    );
    let s = &spans[1];
    assert_eq!(
        decode_blocks(
            &data,
            s.start_bit,
            s.end_bit - 1,
            s.level,
            Kernels::detect(),
            &mut out
        )
        .unwrap_err()
        .kind,
        ErrorKind::RangeOvershoot
    );
    let mut bad = data.clone();
    let bit = (s.start_bit + 48) as usize;
    bad[bit / 8] ^= 128 >> (bit % 8);
    let mut iter = scan(&bad);
    assert!(iter.next().unwrap().is_ok() && iter.next().unwrap().is_ok());
    let err = iter.find_map(Result::err).unwrap();
    assert!(matches!(err.kind, ErrorKind::StreamCrc { .. }));
    let err = decode_blocks(
        &bad,
        s.start_bit,
        s.end_bit,
        s.level,
        Kernels::detect(),
        &mut out,
    )
    .unwrap_err();
    assert!(matches!(err.kind, ErrorKind::BlockCrc { .. }));
    assert_eq!(err.block, Some(0));
    assert_eq!(decode(&bad).unwrap_err().block, Some(1));
    out.clear();
    let e = BzReader::parallel(std::io::Cursor::new(bad), 2)
        .read_to_end(&mut out)
        .unwrap_err();
    assert_eq!(e.kind(), std::io::ErrorKind::InvalidData);
    assert_eq!(
        e.get_ref().unwrap().downcast_ref::<Error>().unwrap().block,
        Some(1)
    );
    println!("altered block 1: scan yielded span, later StreamCrc. Range BlockCrc at 0. Reader InvalidData at 1 after {} bytes",out.len());
    Ok(())
}
