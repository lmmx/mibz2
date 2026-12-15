// No rank directory. Directly wire a deferred fraction of short bands.
// As the OutQ cursor passes each digit fragment retain a reference only.
#[inline(never)]
fn run<
    const C: usize,
    const STRIDE: usize,
    const START: u32,
    const FIN: u32,
    const MIN: usize,
    const UPPER: bool,
>(
    o: &mut Kernel,
    m: usize,
    mark: u32,
    out: &[u8],
    heads: &outq::Heads,
    cursors: &[usize; 256],
    bits: u32,
) -> bool {
    const RADIX: u32 = 128;
    let base = o.lens.len() as u32;
    let count = ((FIN - START) * RADIX) as usize;
    if m < 96 || o.lens.len() + count > (u32::MAX >> bits).min(65535) as usize {
        return false;
    }
    let mut pending = Vec::with_capacity(512);
    let edges = &mut o.edges[..m];
    let mut k = 0;
    let mut lo = m;
    let mut hi = 0;
    for a in 0..256 {
        let end = cursors.get(a + 1).copied().unwrap_or(o.bands.len());
        let bands = &o.bands[cursors[a]..end];
        if bands.is_empty() {
            continue;
        }
        let mut q = outq::ReaderOf::<C, STRIDE>::new(out, &o.spill, heads, a);
        for &b in bands {
            let n = (b.end() - k) as usize;
            k = b.end();
            let mut p = b.dst() as usize;
            let code = b.code();
            if !(START..FIN).contains(&code) || n < MIN {
                q.wire(&mut edges[p..p + n], code << bits);
            } else {
                lo = lo.min(p);
                hi = hi.max(p + n);
                q.fragments(n, |src, e| {
                    pending.push(Frag {
                        lo: p as u32,
                        src,
                        code,
                        hi: e,
                        band: 0,
                    });
                    p += src.len() / 2;
                });
            }
        }
    }
    if pending.is_empty() {
        return true;
    }
    let mut protection = [(0, 0); 96];
    let mut total = 0;
    for i in 0..96 {
        let y = (mark as usize + i * m / 96) % m;
        if (y >= hi) || (!UPPER && y < lo) {
            protection[total] = (y, std::mem::replace(&mut edges[y], u32::MAX));
            total += 1;
        }
    }
    let mut rows = 0;
    for &f in &pending {
        let start = f.lo as usize;
        let word = (f.code << bits) | f.hi;
        let tag = (base + (f.code - START) * RADIX) << bits;
        if UPPER && f.target(f.len() - 1) < hi as u32 {
            outq::fill_fwd_overlap(&mut edges[start..start + f.len()], f.src, word);
            continue;
        }
        let strip = hi - lo;
        for (j, pair) in f.src.chunks_exact(2).enumerate() {
            let y = (f.hi | u16::from_le_bytes([pair[0], pair[1]]) as u32) as usize;
            let old = edges[y];
            let valid = if UPPER {
                y >= hi
            } else {
                y.wrapping_sub(lo) >= strip
            };
            let take = valid & (old < (RADIX << bits));
            let pair = tag.wrapping_add(old);
            edges[start + j] = if take { pair } else { word | y as u32 };
            if cfg!(audit) {
                rows += take as usize
            }
        }
    }
    for &(at, e) in &protection[..total] {
        edges[at] = e
    }
    if cfg!(audit) {
        let mut stock = vec![0; m];
        super::wire_fwd_edges::<C, STRIDE>(
            out,
            &o.spill,
            heads,
            &o.bands,
            cursors,
            bits,
            false,
            &mut stock,
            &mut [],
        );
        for (&x, &e) in stock.iter().zip(edges.iter()) {
            if e >> bits < base {
                assert_eq!(x, e);
                continue;
            }
            let y = (x & ((1 << bits) - 1)) as usize;
            assert!(protection[..total].iter().all(|&(a, _)| a != y));
            assert_eq!(
                e,
                ((base + ((x >> bits) - START) * RADIX) << bits) + stock[y]
            );
        }
        Counts {
            blocks: 1,
            retained: m,
            offered: rows,
            frags: pending.len(),
            fragbytes: std::mem::size_of_val(&pending[..]),
            ..Counts::default()
        }
        .add();
    }
    o.tour.pair_base = o.lens.len();
    o.inline16.reserve(count);
    for a in START..FIN {
        for b in 0..RADIX {
            let mut p = [0; 16];
            p[0] = a as u8;
            p[1] = b as u8;
            o.inline16.push(p);
        }
    }
    o.lens.resize(base as usize + count, 2);
    true
}
pub(super) fn wire<const C: usize, const STRIDE: usize>(
    o: &mut Kernel,
    m: usize,
    mark: u32,
    out: &[u8],
    heads: &outq::Heads,
    cursors: &[usize; 256],
    bits: u32,
) -> bool {
    match MODE.load(Relaxed) {
        1 => run::<C, STRIDE, 48, 53, 1, true>(o, m, mark, out, heads, cursors, bits),
        2 => run::<C, STRIDE, 48, 53, 64, true>(o, m, mark, out, heads, cursors, bits),
        3 => run::<C, STRIDE, 48, 58, 64, false>(o, m, mark, out, heads, cursors, bits),
        _ => false,
    }
}
