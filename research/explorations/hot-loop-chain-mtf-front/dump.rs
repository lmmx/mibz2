// Appended to the crate root at the pin: dumps every records-route, pos256-free compact block
// (the blocks `front_compact` sends to `front_avx2_u8`) as
// [max_len u32][m u32][eob u32][seq_to_unseq 256][bytes m] little-endian, and its front result digest.
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&args[1]).unwrap();
    let mut out = Vec::new();
    let mut sc = stream::Scanner::new(stream::SliceSource(&data[..]));
    let (mut all, mut taken, mut side) = (0, 0, 0);
    while let stream::CompactEvent::Block { symbols: b, .. } = sc.next_compact(Default::default()).unwrap() {
        all += 1;
        if !runs::takes_runs_compact(&b) { continue; }
        if !b.syms.pos256.is_empty() { side += 1; continue; }
        taken += 1;
        out.extend_from_slice(&(b.max_len as u32).to_le_bytes());
        out.extend_from_slice(&(b.syms.bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(&(b.eob as u32).to_le_bytes());
        out.extend_from_slice(&b.seq_to_unseq);
        out.extend_from_slice(&b.syms.bytes);
    }
    std::fs::write(&args[2], &out).unwrap();
    eprintln!("{}: {all} blocks, {taken} records-route u8 dumped, {side} records-route with pos256", args[1]);
}
