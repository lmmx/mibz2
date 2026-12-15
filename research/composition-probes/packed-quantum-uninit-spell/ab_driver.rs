// Included in the isolated `ab` child for `bench-packed-quantum-uninit-spell-i9`.
// Consumes every lent byte through the standard `ab` streaming hash (`0bb184f44d120804`).
fn pq_ab_run(
    arm: &str,
    threads: usize,
    path: &str,
    h: &mut Hash,
    last: &dyn Fn(),
) -> Result<(), String> {
    assert_eq!(threads, 10);
    // ARM_CHECK
    let stream = std::fs::read(path).map_err(|e| e.to_string())?;
    assert_eq!(stream.len(), 11854933);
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
    assert_eq!(h.n, 838800784);
    Ok(())
}
