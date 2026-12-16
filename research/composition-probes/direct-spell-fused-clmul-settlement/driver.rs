// Included in the isolated staged `ab` child binaries (`stock-child` and `probe-child`).
// Every arm calls the exact public Rust `mibz2::decode_parallel(&data, threads)` returning
// one complete contiguous `Vec<u8>` (838,800,784 bytes on `wikidata-x4.concat`), with the
// standard `ab` phase marks (`read_s`, `api_s`, `verify_s`, `last_byte_s`) and hash consumption.
const DS_REPEAT_FILE: &str = "wikidata-x4.concat";
const DS_X4_OUT: usize = 838_800_784;

fn ds_is_repeat(path: &str) -> bool {
    std::path::Path::new(path).file_name() == Some(DS_REPEAT_FILE.as_ref())
}

fn ds_compressed_input(path: &str) -> Result<Vec<u8>, String> {
    let raw = std::fs::read(path).map_err(|e| e.to_string())?;
    if !ds_is_repeat(path) {
        return Ok(raw);
    }
    // The plan separately pins both this descriptor and its only source.
    // Do not follow arbitrary paths from the descriptor.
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

fn direct_spell_run(
    arm: &str,
    threads: usize,
    path: &str,
    h: &mut Hash,
    last: &dyn Fn(),
) -> Result<(), String> {
    // SWITCH
    assert_eq!(threads, 10);
    let data = ds_compressed_input(path)?;
    marks().read = Some(Instant::now());
    let out = mibz2::decode_parallel(&data, threads).map_err(|e| e.to_string())?;
    marks().api = Some(Instant::now());
    if ds_is_repeat(path) && out.len() != DS_X4_OUT {
        return Err("wrong x4 output length".into());
    }
    h.update(&out);
    marks().verified = Some(Instant::now());
    last();
    Ok(())
}

// Separate untimed exactness gate run once per cached build before any timed samples.
fn check_direct_spell_x4() {
    let data = ds_compressed_input(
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
    // CHECK_LOOP
}
