// A singleton with code a may absorb a still-singleton successor.
// A completed pair is never swallowed. Exclude entries in the anchor set.
// Bit 31 is available in the temporary encoding for 16/17 bits only.
// For all B, use 4096 at an anchor, and leave that row unpaired.
#[inline(never)]
fn fused<const DESC: bool>(
    r: &Ranks,
    out: &[u8],
    bands: &[Band],
    cursors: &[usize; 256],
    bits: u32,
    edges: &mut [u32],
) {
    let m = r.m as usize;
    let pins = pins(m, r.mark);
    let reserved = 4096u32 << bits;
    // All unbuilt rows are unabsorbable; pinned ones have a distinct marker.
    edges[..m].fill(256 << bits);
    for x in pins {
        edges[x] = reserved;
    }
    for t in 0..256 {
        let a = if DESC { 255 - t } else { t };
        let begin = cursors[a];
        let end = cursors.get(a + 1).copied().unwrap_or(bands.len());
        if begin == end {
            continue;
        }
        let mut q = super::outq::ReaderOf::<CHUNK, STRIDE>::new(
            out,
            &r.queues.spill,
            r.queues.heads.as_ref().unwrap(),
            a,
        );
        let mut k = if begin == 0 {
            0
        } else {
            bands[begin - 1].end()
        };
        for &b in &bands[begin..end] {
            let mut d = b.dst() as usize;
            let span = (b.end() - k) as usize;
            k = b.end();
            let head = b.code();
            if !(32..127).contains(&head) {
                q.wire(&mut edges[d..d + span], head << bits);
                // A low literal is eligible as second even if not a head.
                // Restrict the second interval at comparison time instead.
                continue;
            }
            let hi = head << bits;
            let pair = hi << 7;
            q.parts(span, |raw, epoch| {
                let mut chunks = raw.chunks_exact(16);
                for chunk in &mut chunks {
                    let frame: &[u32; 65536] = edges[epoch as usize..][..65536].try_into().unwrap();
                    let out: [u32; 8] = std::array::from_fn(|j| {
                        let x = u16::from_le_bytes([chunk[2 * j], chunk[2 * j + 1]]);
                        let z = frame[x as usize];
                        let anchor = edges[d + j] & reserved;
                        if z.wrapping_sub(32 << bits) < 95 << bits && anchor == 0 {
                            pair | z
                        } else {
                            hi | anchor | epoch | u32::from(x)
                        }
                    });
                    edges[d..d + 8].copy_from_slice(&out);
                    d += 8;
                }
                for two in chunks.remainder().chunks_exact(2) {
                    let x = epoch | u32::from(u16::from_le_bytes([two[0], two[1]]));
                    let z = edges[x as usize];
                    let anchor = edges[d] & reserved;
                    edges[d] = if z.wrapping_sub(32 << bits) < 95 << bits && anchor == 0 {
                        pair | z
                    } else {
                        hi | anchor | x
                    };
                    d += 1;
                }
            });
        }
    }
    for x in pins {
        edges[x] &= !reserved;
    }
}
