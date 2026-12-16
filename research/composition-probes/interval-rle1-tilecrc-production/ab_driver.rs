// Included in the isolated `examples/ab.rs` child for `bench-interval-rle1-tilecrc-i9`.
// Measures both resident public lent pool (`BzReader::parallel_in_memory` via `drain_lent`)
// and complete contiguous whole-output (`decode_parallel` returning fresh `Vec<u8>`) with
// full allocation, verification, and `ab` hash consumption.
fn interval_rle_run(
    is_whole: bool,
    threads: usize,
    path: &str,
    h: &mut Hash,
    last: &dyn Fn(),
) -> Result<(), String> {
    assert_eq!(threads, 10);
    let stream = std::fs::read(path).map_err(|e| e.to_string())?;
    let is_wikidata = stream.len() == 11_854_933;
    let data = if is_wikidata {
        let rep = stream.repeat(4);
        drop(stream);
        rep
    } else {
        stream
    };
    if is_whole {
        marks().read = Some(Instant::now());
        let out = mibz2::decode_parallel(&data, threads).map_err(|e| e.to_string())?;
        marks().api = Some(Instant::now());
        h.update(&out);
        marks().verified = Some(Instant::now());
        last();
        if is_wikidata {
            assert_eq!(h.n, 838_800_784);
        }
        Ok(())
    } else {
        marks().read = Some(Instant::now());
        let reader = mibz2::BzReader::parallel_in_memory(data, threads);
        if is_wikidata {
            assert!(
                reader.parallel_decoder().is_none(),
                "expected the public whole-block pool on 10T unpinned i9"
            );
        }
        drain_lent(reader, h, last)?;
        marks().api = Some(Instant::now());
        if is_wikidata {
            assert_eq!(h.n, 838_800_784);
        }
        Ok(())
    }
}
