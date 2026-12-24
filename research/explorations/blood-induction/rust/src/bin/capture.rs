//! `capture IN.bz2...`: decode each file with the library's default decoder. With
//! `MIBZ2_CAPTURE=FILE` the patched v0.5.35 writes every Narrow elimination's inputs and
//! final-state hash there. The decode checks every block's CRC.
fn main() {
    for path in std::env::args().skip(1) {
        let out = mibz2::decode(&std::fs::read(&path).unwrap()).unwrap();
        println!("{path}: {} bytes decoded, every CRC checked", out.len());
    }
}
