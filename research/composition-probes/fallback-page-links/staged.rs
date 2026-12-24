// Expand complete records to a small tile. No 32-bit table survives the fill.
// Keep 127 rows for the final record and seven rows of speculative slack.
const LIMIT: usize = 2040;
const SPACE: usize = 2176;

#[inline(always)]
fn store(t: &mut [u8], mut row: u32, mut links: &[u32]) {
    if row & 1 != 0 {
        mark(t, row, links[0]);
        row += 1;
        links = &links[1..];
    }
    let a = offset(row);
    let pairs = links.len() >> 1;
    let dst = &mut t[a..a + 5 * pairs + 8];
    for i in 0..pairs {
        let v = u64::from(links[i * 2]) | (u64::from(links[i * 2 + 1]) << 20);
        dst[5 * i..5 * i + 8].copy_from_slice(&v.to_le_bytes());
    }
    if links.len() & 1 != 0 {
        dst[5 * pairs..5 * pairs + 4].copy_from_slice(&links[2 * pairs].to_le_bytes());
    }
}

fn fill(
    t: &mut [u8],
    mut records: &[u16],
    next: &mut [u32; 256],
    ends: &[u32; 256],
    gaps: &[u32; 256],
) {
    let mut scratch = [0u32; SPACE];
    let mut pos = 0u32;
    let mut f = 0;
    while !records.is_empty() {
        let mut z = 0;
        while z < LIMIT && !records.is_empty() {
            let code = records[0];
            records = &records[1..];
            let c = (code >> 8) as usize;
            let len = (code & 255) as u32;
            let mut d = next[c];
            next[c] += len;
            let end = z + len as usize;
            loop {
                let v = [d, d + 1, d + 2, d + 3, d + 4, d + 5, d + 6, d + 7];
                scratch[z..z + 8].copy_from_slice(&v);
                z += 8;
                if z >= end {
                    break;
                }
                d += 8;
            }
            z = end;
        }
        let mut rest = &scratch[..z];
        while !rest.is_empty() {
            while pos == ends[f] {
                f += 1;
            }
            let n = rest.len().min((ends[f] - pos) as usize);
            store(t, pos + gaps[f], &rest[..n]);
            rest = &rest[n..];
            pos += n as u32;
        }
    }
}
