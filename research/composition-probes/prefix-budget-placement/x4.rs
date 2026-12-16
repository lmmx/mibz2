// These functions are in the isolated benchmark harness only.
// The actual decoder receives a byte slice and the requested thread count.
const REPEAT_FILE: &str = "wikidata-x4.concat";
const X4_OUT: usize = 838_800_784;

fn is_repeat(path: &str) -> bool {
    std::path::Path::new(path).file_name() == Some(REPEAT_FILE.as_ref())
}

fn compressed_input(path: &str) -> Result<Vec<u8>, String> {
    let raw = std::fs::read(path).map_err(|e| e.to_string())?;
    if !is_repeat(path) {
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

// One separate process before sampling. No timers or measurement records.
// Force the direct arm here so this check also exercises it on a build VM.
// Only the two measured arms use the real dispatch with no overrides.
fn check_placement_x4() {
    let data =
        compressed_input("research/composition-probes/prefix-budget-placement/wikidata-x4.concat")
            .unwrap();
    let sha = |bytes: &[u8]| {
        let mut h = Sha256::new();
        h.update(bytes);
        h.hex()
    };
    assert_eq!(
        sha(&data),
        "0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e"
    );
    let reference = mibz2::decode_parallel(&data, 10).unwrap();
    assert_eq!(reference.len(), X4_OUT);
    assert_eq!(
        sha(&reference),
        "02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf"
    );
    let (out, width) = mibz2::placed::contiguous::budget::probe(&data, 10, 10, usize::MAX).unwrap();
    assert_eq!(width, 10);
    assert!(out == reference);
    let mut h = Hash::new();
    h.update(&out);
    assert_eq!(h.finish(), "0bb184f44d120804");
    eprintln!("placement x4 exact, {} bytes, width {width}", out.len());
}
