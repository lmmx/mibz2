use mibz2::decode_parallel;
use mibz2::placed::contiguous::{decode_whole, try_decode_into};
use std::path::Path;
fn main() {
    for path in std::env::args().skip(1) {
        let name = Path::new(&path).file_stem().unwrap().to_str().unwrap();
        let data = std::fs::read(&path).unwrap();
        let expected = decode_parallel(&data, 4).unwrap();
        let n = expected.len();
        let mut guarded = vec![0x6e; n + 35];
        let direct = try_decode_into(&data, &mut guarded[17..17 + n], 4);
        assert_eq!(direct, Some(n), "{path}");
        assert_eq!(&guarded[..17], &[0x6e; 17]);
        assert_eq!(&guarded[17 + n..], &[0x6e; 18]);
        assert!(
            guarded[17..17 + n] == *expected,
            "{path} destination differed"
        );
        drop(guarded);
        let (owned, fallback) = decode_whole(&data, 4, 4).unwrap();
        assert!(owned == expected, "{path} vector differed");
        if matches!(name, "wikidata" | "text" | "text-x8" | "random") {
            assert!(!fallback, "{name} requires direct output");
        }
        println!(
            "{name} bytes={n} guarded=direct vector={}",
            if fallback { "fallback" } else { "direct" }
        );
        drop(owned);
        drop(expected);
    }
}
