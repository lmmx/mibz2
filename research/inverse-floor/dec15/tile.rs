// Keep only eligible literal slices, represented by compact descriptors.
// All offsets are relative to the already live output allocation.
const STRIP: usize = if cfg!(sixteen) {
    16
} else if cfg!(four) {
    4
} else {
    8
};
const SPACING: usize = if cfg!(fine) {
    8
} else if cfg!(huge) {
    128
} else {
    32
};
const MINIMUM: usize = if cfg!(long) { 128 } else { STRIP };
#[derive(Clone, Copy)]
struct Descriptor(u64);
// lo:20, length:10, byte offset:20, exit epoch:4, code:6.
// n<=900000, one OutQ chunk at most 1008 ranks. Skip overflow chunks.
impl Descriptor {
    #[inline(always)]
    fn view(o: &[u8], src: &[u8], lo: usize, b: u32, hi: u32) -> Option<Self> {
        let off = (src.as_ptr() as usize).wrapping_sub(o.as_ptr() as usize);
        let n = src.len() / 2;
        if off > o.len() || off + src.len() > o.len() || off >= 1 << 20 || n >= 1024 {
            return None;
        }
        Some(Descriptor(
            lo as u64
                | (n as u64) << 20
                | (off as u64) << 30
                | ((hi >> 16) as u64) << 50
                | ((b - S) as u64) << 54,
        ))
    }
    fn lo(self) -> usize {
        self.0 as usize & 0xfffff
    }
    fn len(self) -> usize {
        (self.0 >> 20) as usize & 1023
    }
    fn off(self) -> usize {
        (self.0 >> 30) as usize & 0xfffff
    }
    fn high(self) -> u32 {
        ((self.0 >> 50) as u32 & 15) << 16
    }
    fn code(self) -> u32 {
        (self.0 >> 54) as u32
    }
    fn bytes(self, out: &[u8]) -> &[u8] {
        &out[self.off()..][..2 * self.len()]
    }
    fn mark(self, t: &mut [Descriptor]) {
        let l = self.lo().div_ceil(SPACING);
        let h = (self.lo() + self.len()).div_ceil(SPACING);
        t[l..h].fill(self);
    }
}
#[inline(always)]
fn load16(a: &[u8], i: usize) -> u32 {
    u16::from_le_bytes([a[2 * i], a[2 * i + 1]]) as u32
}

#[allow(clippy::too_many_arguments)]
#[inline(never)]
fn write<const CONTIG: bool>(
    f: Descriptor,
    out: &[u8],
    t: &[Descriptor],
    anchor: &[u64],
    edges: &mut [u32],
    bits: u32,
    base: u32,
    c: &mut Counts,
) {
    let input = f.bytes(out);
    let hi = f.high();
    let ordinary = hi | ((S + f.code()) << bits);
    let tag = (base + f.code() * WIDTH) << bits;
    let n = f.len();
    let d = &mut edges[f.lo()..][..n];
    let mut i = 0;
    while i + STRIP <= n {
        let src = &input[2 * i..2 * (i + STRIP)];
        let ys = |j: usize| (hi | load16(src, j)) as usize;
        let (y, z) = (ys(0), ys(STRIP - 1));
        let g = t[y.div_ceil(SPACING)];
        let dst = &mut d[i..i + STRIP];
        if (g.lo() <= y) & (z.wrapping_sub(g.lo()) < g.len()) & (!CONTIG || z == y + STRIP - 1) {
            let term = g.high() | tag.wrapping_add(g.code() << bits);
            let target = g.bytes(out);
            if cfg!(audit) {
                c.certified += STRIP;
                let line = |r: usize| (target.as_ptr() as usize + 2 * (r - g.lo())) >> 6;
                c.one_line += STRIP * usize::from(line(y) == line(z));
            }
            if z == y + STRIP - 1 {
                let j = 2 * (y - g.lo());
                if cfg!(audit) {
                    c.contiguous += STRIP
                }
                // If a mark may intervene, test it instead of rejecting
                // the complete target interval.
                if y / 64 == z / 64 && anchor[y / 64] >> (y % 64) & ((1 << STRIP) - 1) == 0 {
                    outq::fill_fwd_overlap(dst, &target[j..j + 2 * STRIP], term);
                    if cfg!(audit) {
                        c.offered += STRIP;
                    }
                    i += STRIP;
                    continue;
                }
            }
            for j in 0..STRIP {
                let a = ys(j);
                let protect = anchor[a / 64] >> (a % 64) & 1 != 0;
                let fast = term | load16(target, a - g.lo());
                dst[j] = if protect { ordinary | a as u32 } else { fast };
                if cfg!(audit) {
                    c.anchor_veto += protect as usize;
                    c.offered += (!protect) as usize
                }
            }
        } else {
            outq::fill_fwd_overlap(dst, src, ordinary)
        }
        i += STRIP;
    }
    if i != n {
        outq::fill_fwd_overlap(&mut d[i..], &input[2 * i..], ordinary)
    }
}
#[inline(never)]
fn record<const C: usize, const STRIDE: usize, const ONLINE: bool>(
    o: &mut Kernel,
    m: usize,
    out: &[u8],
    heads: &outq::Heads,
    cursors: &[usize; 256],
    bits: u32,
    t: &mut [Descriptor],
    guard: &[u64],
    v: &mut Vec<Descriptor>,
    c: &mut Counts,
) {
    let mut k = 0;
    let edges = &mut o.edges[..m];
    let base = o.lens.len() as u32;
    for a in 0..256 {
        let end = cursors.get(a + 1).copied().unwrap_or(o.bands.len());
        let bands = &o.bands[cursors[a]..end];
        if bands.is_empty() {
            continue;
        }
        let mut q = outq::ReaderOf::<C, STRIDE>::new(out, &o.spill, heads, a);
        for &b in bands {
            let span = (b.end() - k) as usize;
            k = b.end();
            let mut lo = b.dst() as usize;
            if (span < MINIMUM && (!cfg!(merge) || ONLINE)) || !fits(b.code()) {
                q.wire(&mut edges[lo..lo + span], b.code() << bits);
            } else {
                q.fragments(span, |src, hi| {
                    let len = src.len() / 2;
                    let f = if len >= MINIMUM || (cfg!(merge) && !ONLINE) {
                        Descriptor::view(out, src, lo, b.code(), hi)
                    } else {
                        None
                    };
                    if let Some(f) = f {
                        if cfg!(merge) && !ONLINE {
                            let previous = v.last_mut();
                            if let Some(g) = previous {
                                if g.lo() + g.len() == lo
                                    && g.high() == hi
                                    && g.code() == f.code()
                                    && g.off() + 2 * g.len() == f.off()
                                    && g.len() + len < 1024
                                {
                                    g.0 += (len as u64) << 20;
                                    lo += len;
                                    return;
                                }
                            }
                            v.push(f);
                            lo += len;
                            return;
                        }
                        f.mark(t);
                        if cfg!(audit) {
                            c.frags += 1;
                            c.lits += len
                        }
                        if ONLINE {
                            write::<false>(f, out, t, guard, edges, bits, base, c)
                        } else {
                            v.push(f)
                        }
                    } else {
                        outq::fill_fwd_overlap(
                            &mut edges[lo..lo + len],
                            src,
                            hi | (b.code() << bits),
                        )
                    }
                    lo += len;
                });
            }
        }
    }
    if cfg!(merge) && !ONLINE {
        for &f in v.iter() {
            if f.len() >= MINIMUM {
                f.mark(t);
            }
            if cfg!(audit) {
                c.frags += 1;
                c.lits += f.len();
            }
        }
    }
}
#[inline(never)]
pub(super) fn wire<const C: usize, const STRIDE: usize>(
    o: &mut Kernel,
    m: usize,
    mark: u32,
    out: &[u8],
    heads: &outq::Heads,
    cursors: &[usize; 256],
    bits: u32,
) -> bool {
    let mode = MODE.load(Relaxed);
    if mode == 0 {
        return false;
    }
    let start = tick();
    let stop = (u32::MAX >> bits).min(u16::MAX as u32);
    let base = o.lens.len() as u32;
    if m < 96 || base + SLOTS as u32 > stop {
        return false;
    }
    let mut c = Counts {
        blocks: 1,
        retained: m,
        bands: o.bands.len(),
        ..Counts::default()
    };
    let mut index = vec![Descriptor(0); m.div_ceil(SPACING) + 1];
    let mut v = if mode == 4 {
        Vec::new()
    } else {
        Vec::with_capacity(2048)
    };
    let augment = !matches!(mode, 1 | 5);
    let mut guard = if augment {
        vec![0; m.div_ceil(64)]
    } else {
        Vec::new()
    };
    if augment {
        for i in 0..96 {
            let j = (mark as usize + i * m / 96) % m;
            guard[j / 64] |= 1u64 << (j % 64);
        }
    }
    let split = tick();
    if mode == 4 {
        record::<C, STRIDE, true>(
            o, m, out, heads, cursors, bits, &mut index, &guard, &mut v, &mut c,
        )
    } else {
        record::<C, STRIDE, false>(
            o, m, out, heads, cursors, bits, &mut index, &guard, &mut v, &mut c,
        )
    }
    let recorded = tick();
    let edges = &mut o.edges[..m];
    match mode {
        1 | 5 => {
            std::hint::black_box(&index);
            for &f in &v {
                outq::fill_fwd_overlap(
                    &mut edges[f.lo()..][..f.len()],
                    f.bytes(out),
                    f.high() | ((S + f.code()) << bits),
                );
            }
        }
        2 => {
            for &f in &v {
                write::<false>(f, out, &index, &guard, edges, bits, base, &mut c);
            }
        }
        3 => {
            for &f in &v {
                write::<true>(f, out, &index, &guard, edges, bits, base, &mut c);
            }
        }
        4 => {}
        _ => unreachable!(),
    }
    let filled = tick();
    if cfg!(audit) {
        c.direntries = index.len();
        c.dirbytes = index.len() * 8;
        c.fragbytes = v.len() * 8;
        c.anchorbytes = guard.len() * 8;
        c.peak_dir = index.capacity() * 8;
        c.peak_frags = v.capacity() * 8;
        c.peak_anchor = guard.capacity() * 8;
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
        let mut joined = 0;
        for (&x, &e) in stock.iter().zip(edges.iter()) {
            if e >> bits < base {
                assert_eq!(x, e);
                continue;
            }
            let y = (x & ((1 << bits) - 1)) as usize;
            let z = stock[y];
            assert!(fits(x >> bits) && fits(z >> bits));
            assert!(guard[y / 64] >> (y % 64) & 1 == 0);
            assert_eq!(e, ((base + ((x >> bits) - S) * WIDTH - S) << bits) + z);
            c.overlap += (edges[y] >> bits >= base) as usize;
            joined += 1;
        }
        assert_eq!(joined, c.offered);
    }
    drop(v);
    drop(guard);
    drop(index);
    if augment || mode == 5 {
        extend(o);
    }
    let done = tick();
    c.frags_ns = delta(start, split);
    c.dir_ns = delta(split, recorded);
    c.fill_ns = delta(recorded, filled);
    c.extend_ns = delta(filled, done);
    c.wire_ns = delta(start, done);
    c.add();
    true
}
