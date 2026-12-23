//! `trace FILE`: one worker of the shipped direct route over FILE, twice in one process so the
//! second call's scratch is freshly allocated exactly as the first's. Prints the destination's
//! address range for the replay (`sim.c`), then decodes once.
use std::io::Write;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[2]).unwrap();
    match a[1].as_str() {
        "trace" => {
            let len: usize = a[3].parse().unwrap();
            // Reserved and untouched: `vec![0; n]` maps zero pages, as `try_zeroed` does.
            let mut dst = vec![0u8; len + (4 << 20)];
            eprintln!(
                "DST {:x} {:x}",
                dst.as_ptr() as usize,
                dst.as_ptr() as usize + dst.len()
            );
            let n = mibz2::placed::contiguous::try_decode_into(&data, &mut dst, 1)
                .expect("direct route");
            assert_eq!(n, len);
        }
        "plain" => {
            let out = mibz2::decode(&data).unwrap();
            std::io::stdout().write_all(&out).unwrap();
        }
        m => panic!("mode {m}"),
    }
}
