#![forbid(unsafe_code)]
#![allow(dead_code)]
const HIGH: usize = 8;
const SEED: u64 = 2026121222;
fn render_path(
    p: &Path,
    mode: usize,
    out: &mut Vec<u8>,
    base: usize,
    buf: &mut Vec<u64>,
) -> Option<usize> {
    p.play(mode, out, base, buf)
}
include!("sealtrial.rs");
