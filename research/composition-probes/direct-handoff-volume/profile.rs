//! Callgrind only. No timer and no API placement decision in this binary.
#![forbid(unsafe_code)]
use mibz2::placed::contiguous::decode_direct_within;

fn main() {
    let mut args = std::env::args_os().skip(1);
    let data = std::fs::read(args.next().unwrap()).unwrap();
    let expected: usize = args.next().unwrap().to_str().unwrap().parse().unwrap();
    for required in [
        std::is_x86_feature_detected!("avx2"),
        std::is_x86_feature_detected!("bmi1"),
        std::is_x86_feature_detected!("bmi2"),
        std::is_x86_feature_detected!("lzcnt"),
        std::is_x86_feature_detected!("popcnt"),
    ] {
        assert!(required, "ranks ISA unavailable");
    }
    let (output, refused) = decode_direct_within(&data, 1, usize::MAX, usize::MAX).unwrap();
    assert!(!refused);
    assert_eq!(output.len(), expected);
    // The caller checks the full output, outside the collection region.
    std::io::Write::write_all(&mut std::io::stdout().lock(), &output).unwrap();
}
