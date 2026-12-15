// Included in the isolated ab child. The normal ab hash consumes every loan.
fn direct_spell_run(
    arm: &str,
    threads: usize,
    path: &str,
    h: &mut Hash,
    last: &dyn Fn(),
) -> Result<(), String> {
    // SWITCH
    assert_eq!(threads, 10);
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
