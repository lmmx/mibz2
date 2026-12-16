// Included in the isolated ab child for bench-flat-outq-wide-spell-lifetime-i9.
// Runs the exact public whole-block pool (`BzReader::parallel_in_memory`) on Wikidata x4
// (838,800,784 decoded bytes) with full ab streaming hash consumption (`0bb184f44d120804`).
fn composed_i9_run(
    threads: usize,
    path: &str,
    h: &mut Hash,
    last: &dyn Fn(),
) -> Result<(), String> {
    assert_eq!(threads, 10);
    let stream = std::fs::read(path).map_err(|e| e.to_string())?;
    assert_eq!(stream.len(), 11_854_933);
    let data = stream.repeat(4);
    drop(stream);
    marks().read = Some(Instant::now());
    let reader = mibz2::BzReader::parallel_in_memory(data, threads);
    assert!(
        reader.parallel_decoder().is_none(),
        "expected the public whole-block pool"
    );
    drain_lent(reader, h, last)?;
    marks().api = Some(Instant::now());
    assert_eq!(h.n, 838_800_784);
    Ok(())
}
