// Included in the isolated staged `examples/ab.rs` for physical i9 cooperative execution.
// Measures BOTH public in-memory pooled lent delivery (`BzReader::parallel_in_memory`) AND
// complete contiguous whole-output (`mibz2::decode_parallel`, charging allocation + decode +
// verification + final consumption) on Wikidata ×4 (838,800,784 B) and pinned guard corpora.
fn osf_guarded_run(
    arm: &str,
    threads: usize,
    path: &str,
    h: &mut Hash,
    last: &dyn Fn(),
) -> Result<(), String> {
    // EXPECTED_ARM_ASSERT
    assert!(matches!(threads, 2 | 4 | 5 | 10), "unexpected threads {threads}");
    let stream = std::fs::read(path).map_err(|e| e.to_string())?;
    let is_wikidata = stream.len() == 11_854_933;
    let data = if is_wikidata {
        let rep = stream.repeat(4);
        drop(stream);
        rep
    } else {
        stream
    };
    marks().read = Some(Instant::now());
    if arm.ends_with("-lent") {
        let reader = mibz2::BzReader::parallel_in_memory(data, threads);
        drain_lent(reader, h, last)?;
        marks().api = Some(Instant::now());
    } else if arm.ends_with("-whole") {
        let out = mibz2::decode_parallel(&data, threads).map_err(|e| e.to_string())?;
        marks().api = Some(Instant::now());
        h.update(&out);
        marks().last_byte = Some(Instant::now());
        last();
        marks().verified = Some(Instant::now());
        drop(out);
    } else {
        return Err(format!("unknown osf_guarded arm: {arm}"));
    }
    if is_wikidata {
        assert_eq!(h.n, 838_800_784);
    }
    Ok(())
}
