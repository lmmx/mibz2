// Store a whole short record, or repeat every six rows for longer records.
// A 4-bit offset consumes the preceding link's top nibble in the same byte.
// The preceding link is known in a register. At a page gap we restart even.
#[inline(always)]
fn emit(t: &mut [u8], row: u32, dst: u32, previous: u32, width: u32) {
    const SPREAD: u128 = 1 | 1 << 20 | 1 << 40 | 1 << 60 | 1 << 80 | 1 << 100;
    const IOTA: u128 = 1 << 20 | 2 << 40 | 3 << 60 | 4 << 80 | 5 << 100;
    let a = offset(row);
    let mut v = u128::from(dst) * SPREAD + IOTA;
    if row & 1 != 0 {
        v = (v << 4) | u128::from(previous >> 16);
    }
    t[a..a + 16].copy_from_slice(&v.to_le_bytes());
    let mut i = 6;
    while i < width {
        v += (6 * SPREAD) << ((row & 1) * 4);
        // The fourth bit of the first byte, if carried, is now obsolete.
        // Replace the low nibble by the previous row's high four bits.
        if row & 1 != 0 {
            v = (v & !15) | u128::from((dst + i - 1) >> 16);
        }
        let at = a + offset(i);
        t[at..at + 16].copy_from_slice(&v.to_le_bytes());
        i += 6;
    }
}

fn fill(
    t: &mut [u8],
    records: &[u16],
    next: &mut [u32; 256],
    ends: &[u32; 256],
    gaps: &[u32; 256],
) {
    let mut f = 0;
    let mut pos = 0;
    let mut prev = 0;
    let mut boundary = ends[0];
    let mut gap = 0;
    for &z in records {
        let c = (z >> 8) as usize;
        let len = u32::from(z & 255);
        let mut d = next[c];
        next[c] += len;
        let end = pos + len;
        while end > boundary {
            if pos < boundary {
                emit(t, pos + gap, d, prev, boundary - pos);
                d += boundary - pos;
                pos = boundary;
            }
            f += 1;
            boundary = ends[f];
            gap = gaps[f];
        }
        emit(t, pos + gap, d, prev, end - pos);
        prev = next[c] - 1;
        pos = end;
    }
}
