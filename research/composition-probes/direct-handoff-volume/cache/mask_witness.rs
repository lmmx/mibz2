//! Staged audit only. Count enabled lanes from the safe queue interface.
#![forbid(unsafe_code)]
use super::{outq, Kernel, CHUNK, STRIDE, WIRE_MASK8};
mod choice;

pub(super) fn witness(
    k: &Kernel,
    out: &[u8],
    heads: &outq::Heads,
    spill: &outq::Spill,
    cursors: &[usize; 256],
    bits: u32,
    m: usize,
) {
    let mut expected = vec![0u32; k.edges.len()];
    let mut pos = 0;
    let mut fast = 0;
    let mut lanes = [0usize; 3];
    let mut sites = [0usize; 3];
    for (n, row) in WIRE_MASK8.0.iter().enumerate() {
        for (i, x) in row.iter().enumerate() {
            assert_eq!(*x, if i < n { -1 } else { 0 });
        }
    }
    for a in 0..256 {
        let end = cursors.get(a + 1).copied().unwrap_or(k.bands.len());
        if cursors[a] == end {
            continue;
        }
        let mut q = outq::ReaderOf::<CHUNK, STRIDE>::new(out, spill, heads, a);
        for &b in &k.bands[cursors[a]..end] {
            let dst = b.dst() as usize;
            let pack = b.code() << bits;
            let span = b.end() as usize - pos;
            pos += span;
            assert!(dst + span <= m);
            q.wire_with(&mut expected, dst, span, pack, |buf, cur, hi| {
                fast += 1;
                let enabled = choice::masks(span, cur.len(), buf.len() - dst);
                if enabled[0] != 0 {
                    sites[0] += 1;
                    sites[1] += 1;
                }
                if enabled[2] != 0 {
                    sites[2] += 1;
                }
                for i in 0..3 {
                    lanes[i] += WIRE_MASK8.0[enabled[i]].iter().filter(|v| **v < 0).count();
                }
                for (place, src) in buf[dst..dst + span].iter_mut().zip(cur.chunks_exact(2)) {
                    *place = hi | u16::from_le_bytes([src[0], src[1]]) as u32;
                }
            });
        }
    }
    assert_eq!(pos, m);
    assert_eq!(&expected[..m], &k.edges[..m]);
    eprintln!(
        "{m} {} {fast} {} {} {} {} {} {}",
        k.bands.len(),
        sites[0],
        sites[1],
        sites[2],
        lanes[0],
        lanes[1],
        lanes[2]
    );
}
