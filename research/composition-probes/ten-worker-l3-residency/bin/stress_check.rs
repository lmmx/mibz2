//! Differential stress & malformed-input harness for `decode_direct_within` and `decode_parallel`.
//! Usage: stress_check DIR WORKERS
use std::fs;
use std::path::PathBuf;

fn fnv1a_words(bytes: &[u8]) -> u64 {
    bytes.chunks(8).fold(0xcbf2_9ce4_8422_2325u64, |h, c| {
        let mut b = [0u8; 8];
        b[..c.len()].copy_from_slice(c);
        (h ^ u64::from_le_bytes(b)).wrapping_mul(0x100_0000_01b3)
    }) ^ bytes.len() as u64
}

fn fmt_err(e: &mibz2::Error) -> String {
    format!("err kind={:?} block={:?} bit={:?}", e.kind, e.block, e.bit)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = PathBuf::from(&args[1]);
    let w: usize = args[2].parse().unwrap();
    let mut entries: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "bz2"))
        .collect();
    entries.sort();
    for path in entries {
        let name = path.file_name().unwrap().to_string_lossy();
        let data = fs::read(&path).unwrap();
        let d_res = match mibz2::placed::contiguous::decode_direct_within(&data, w, 1 << 30, 1 << 30) {
            Ok((out, fb)) => format!("ok len={} fnv={:016x} fb={fb}", out.len(), fnv1a_words(&out)),
            Err(e) => fmt_err(&e),
        };
        let p_res = match mibz2::decode_parallel(&data, w) {
            Ok(out) => format!("ok len={} fnv={:016x}", out.len(), fnv1a_words(&out)),
            Err(e) => fmt_err(&e),
        };
        println!("{name}\tdirect: {d_res}\tpar: {p_res}");
    }
}
