// Structural oracle. Count how many groups would be required from the
// margins alone. No row vector, scatter, label map or walk is produced.
fn count(r: &[u16], n: usize, primary: u32) {
    const TILE: usize = 49_152;
    let tiles = n.div_ceil(TILE);
    let mut h = vec![vec![0usize; tiles]; 256];
    let mut widths = vec![0usize; tiles];
    let mut pos = 0;
    for &p in r {
        let t = pos / TILE;
        let w = (p & 255) as usize;
        h[(p >> 8) as usize][t] += w;
        widths[t] += w;
        pos += w;
    }
    assert_eq!(pos, n);
    assert!(widths.iter().all(|&w| w <= TILE + 126));
    let active = widths.iter().filter(|&&w| w > 0).count();
    let nonempty = h.iter().flatten().filter(|&&w| w > 0).count();
    // Intersect the F cells, in order, with the same cuts on logical F
    // coordinates. An entry is counted once even when a boundary coincides.
    let mut lines = vec![0; tiles];
    let mut t = 0;
    let mut done = 0;
    for &cell in h.iter().flatten() {
        let mut left = cell;
        while left > 0 {
            let m = left.min(widths[t] - done);
            assert!(m > 0);
            lines[t] += m.div_ceil(30);
            done += m;
            left -= m;
            if done == widths[t] {
                done = 0;
                t += 1;
            }
        }
    }
    assert_eq!((t, done), (active, 0));
    let mut end = 0;
    let mut peak = 0;
    let mut extra = 0;
    for (&w, &real) in widths.iter().zip(&lines).take(active) {
        let start = end;
        end += w;
        // 511 regular anchor slots distributed in proportion to tile
        // width plus one per tile for a primary in any one of them.
        let exits = 511 * end / n - 511 * start / n + 1;
        peak = peak.max(32 * (real + exits));
        extra += exits;
    }
    assert_eq!(extra, 511 + active);
    let groups: usize = lines.iter().sum();
    eprintln!(
        "H {n} {} {primary} {active} {nonempty} {groups} {extra} {peak}",
        r.len()
    );
}
