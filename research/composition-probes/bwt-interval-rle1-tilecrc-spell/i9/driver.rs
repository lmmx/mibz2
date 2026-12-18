// Included in the isolated staged `ab` child binaries (`stock-child`, `fused-child`,
// `qbase-child`, `qearly-child`).
// Every arm calls the exact public Rust `mibz2::decode_parallel(&data, threads)` returning one
// complete contiguous `Vec<u8>` (838,800,784 B on `wikidata-x4.concat`), with standard `ab`
// whole-output phase marks (`read_s`, `api_s`, `verify_s`) and hash consumption.
const DIT_REPEAT_FILE: &str = "wikidata-x4.concat";
const DIT_X4_OUT: usize = 838_800_784;

fn dit_is_repeat(path: &str) -> bool {
    std::path::Path::new(path).file_name() == Some(DIT_REPEAT_FILE.as_ref())
}

fn dit_compressed_input(path: &str) -> Result<Vec<u8>, String> {
    let raw = std::fs::read(path).map_err(|e| e.to_string())?;
    if !dit_is_repeat(path) {
        return Ok(raw);
    }
    if raw != b"corpora/wikidata.bz2\n".repeat(4) {
        return Err("wrong repetition descriptor".into());
    }
    let mut data = std::fs::read("corpora/wikidata.bz2").map_err(|e| e.to_string())?;
    if data.len() != 11_854_933 {
        return Err("wrong Wikidata length".into());
    }
    data.reserve_exact(3 * data.len());
    data.extend_from_within(..);
    data.extend_from_within(..);
    Ok(data)
}

fn deferred_tour_run(
    arm: &str,
    threads: usize,
    path: &str,
    h: &mut Hash,
    last: &dyn Fn(),
) -> Result<(), String> {
    assert_eq!(arm, DIT_EXPECTED_ARM);
    assert_eq!(threads, 10);
    // CONFIG_ARM
    let data = dit_compressed_input(path)?;
    marks().read = Some(Instant::now());
    let out = mibz2::decode_parallel(&data, threads).map_err(|e| e.to_string())?;
    marks().api = Some(Instant::now());
    if dit_is_repeat(path) && out.len() != DIT_X4_OUT {
        return Err("wrong x4 output length".into());
    }
    h.update(&out);
    marks().verified = Some(Instant::now());
    last();
    Ok(())
}

// Separate untimed exactness & active-route witness run once per cached build before any timed samples.
fn check_deferred_tour_x4() {
    let data = dit_compressed_input(
        "research/composition-probes/prefix-budget-placement/wikidata-x4.concat",
    )
    .unwrap();
    let sha = |bytes: &[u8]| {
        let mut s = Sha256::new();
        s.update(bytes);
        s.hex()
    };
    assert_eq!(
        sha(&data),
        "0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e"
    );
    // CONFIG_ARM
    // RESET_WITNESS
    let out = mibz2::decode_parallel(&data, 10).unwrap();
    assert_eq!(out.len(), DIT_X4_OUT);
    assert_eq!(
        sha(&out),
        "02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf"
    );
    let mut h = Hash::new();
    h.update(&out);
    assert_eq!(h.finish(), "0bb184f44d120804");
    // CHECK_WITNESS
    eprintln!("deferred-tour {DIT_EXPECTED_ARM} x4 exact, {} bytes", out.len());
}
