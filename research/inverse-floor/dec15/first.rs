//! Use unmodified OutQ fragments to compute pairs when first storing a link.
#![forbid(unsafe_code)]
use super::{outq, Kernel, INLINE};
use std::{
    sync::{
        atomic::{AtomicUsize, Ordering::Relaxed},
        Mutex,
    },
    time::Instant,
};
static MODE: AtomicUsize = AtomicUsize::new(0);
pub fn set(m: usize) {
    MODE.store(m, Relaxed)
}
pub const LAST: usize = 6;
const S: u32 = 43;
const WIDTH: u32 = 64;
const SLOTS: usize = (WIDTH * WIDTH) as usize;
const GROUP: usize = 8;
#[derive(Clone, Copy)]
struct Frag<'a> {
    src: &'a [u8],
    lo: u32,
    code: u32,
    hi: u32,
    band: u32,
}
impl Frag<'_> {
    fn len(self) -> usize {
        self.src.len() / 2
    }
    fn end(self) -> u32 {
        self.lo + self.len() as u32
    }
    fn target(self, i: usize) -> u32 {
        self.hi | u32::from(u16::from_le_bytes([self.src[2 * i], self.src[2 * i + 1]]))
    }
}
macro_rules! define{
    ($($key:ident),*)=>{
        #[derive(Default,Debug)]
        pub struct Counts {$( $key:usize, )* peak_frags:usize,peak_dir:usize,peak_anchor:usize}
        impl Counts {
            fn add(self){
                if cfg!(audit)||cfg!(meter){
                    let mut g=COUNTS.lock().unwrap();let z=g.get_or_insert_with(Counts::default);
                    $(z.$key+=self.$key;)*
                    z.peak_frags=z.peak_frags.max(self.peak_frags);z.peak_dir=z.peak_dir.max(self.peak_dir);z.peak_anchor=z.peak_anchor.max(self.peak_anchor);
                }
            }
        }
    }
}
define!(
    blocks,
    retained,
    bands,
    frags,
    lits,
    full,
    targetband,
    targetepoch,
    targetfrag,
    fits,
    certified,
    one_line,
    contiguous,
    selected,
    anchor_veto,
    offered,
    overlap,
    actual,
    steps,
    wrong,
    used,
    retry,
    direntries,
    compare,
    targets,
    dirbytes,
    fragbytes,
    anchorbytes,
    base_ns,
    frags_ns,
    dir_ns,
    guard_ns,
    fill_ns,
    extend_ns,
    chase_ns,
    spell_ns,
    wire_ns
);
static COUNTS: Mutex<Option<Counts>> = Mutex::new(None);
pub fn report() -> Counts {
    COUNTS.lock().unwrap().take().unwrap_or_default()
}
pub(super) fn tick() -> Option<Instant> {
    cfg!(meter).then(Instant::now)
}
fn delta(a: Option<Instant>, b: Option<Instant>) -> usize {
    if cfg!(meter) {
        (b.unwrap() - a.unwrap()).as_nanos() as usize
    } else {
        0
    }
}
pub(super) fn base(a: Option<Instant>, m: usize) {
    if cfg!(meter) || cfg!(audit) {
        let ns = delta(a, tick());
        Counts {
            blocks: 1,
            retained: m,
            base_ns: ns,
            wire_ns: ns,
            ..Counts::default()
        }
        .add()
    }
}
pub(super) fn expanded(steps: usize, actual: usize, m: usize) {
    Counts {
        steps,
        actual,
        wrong: usize::from(steps + actual != m),
        ..Counts::default()
    }
    .add()
}
pub(super) fn phases(a: Option<Instant>, b: Option<Instant>) {
    if cfg!(meter) {
        Counts {
            chase_ns: delta(a, b),
            spell_ns: delta(b, tick()),
            ..Counts::default()
        }
        .add()
    }
}
pub(super) fn outcome(ok: bool) {
    if cfg!(audit) {
        Counts {
            used: ok as usize,
            retry: (!ok) as usize,
            ..Counts::default()
        }
        .add()
    }
}
fn extend(o: &mut Kernel) {
    let z = o.lens.len();
    o.inline16.reserve(SLOTS);
    for a in S..S + WIDTH {
        for b in S..S + WIDTH {
            let mut pair = [0; INLINE];
            pair[0] = a as u8;
            pair[1] = b as u8;
            o.inline16.push(pair);
        }
    }
    o.lens.resize(z + SLOTS, 2);
    o.tour.pair_base = z;
}
fn fits(a: u32) -> bool {
    a.wrapping_sub(S) < WIDTH
}
#[inline(never)]
fn census(m: usize, fs: &[Frag<'_>], c: &mut Counts) {
    let mut owner = vec![usize::MAX; m];
    let mut last = 0;
    for (i, &f) in fs.iter().enumerate() {
        let slice = &mut owner[f.lo as usize..f.end() as usize];
        assert!(slice.iter().all(|&x| x == usize::MAX));
        slice.fill(i);
        if f.code < 256 {
            assert!(f.lo >= last);
            last = f.end();
        }
        assert!((1..f.len()).all(|j| f.target(j) > f.target(j - 1)));
    }
    assert!(owner.iter().all(|&x| x != usize::MAX));
    for &f in fs.iter().filter(|f| f.code < 256) {
        c.lits += f.len();
        for start in (0..f.len() / GROUP).map(|i| i * GROUP) {
            c.full += GROUP;
            let (y, z) = (f.target(start), f.target(start + GROUP - 1));
            let u = fs[owner[y as usize]];
            let v = fs[owner[z as usize]];
            if u.code >= 256 || u.band != v.band {
                continue;
            }
            c.targetband += GROUP;
            if u.hi != v.hi {
                continue;
            }
            c.targetepoch += GROUP;
            if u.lo != v.lo {
                continue;
            }
            c.targetfrag += GROUP;
            if fits(f.code) && fits(u.code) {
                c.fits += GROUP;
            }
        }
    }
}
#[inline(never)]
fn verify(edges: &[u32], fs: &[Frag<'_>], base: u32, bits: u32, guard: &[u64], c: &mut Counts) {
    let mask = (1 << bits) - 1;
    let mut whole = vec![0; edges.len()];
    for &f in fs {
        for j in 0..f.len() {
            whole[f.lo as usize + j] = (f.code << bits) | f.target(j);
        }
    }
    let mut total = 0;
    for (&x, &e) in whole.iter().zip(edges) {
        if e >> bits < base {
            assert_eq!(e, x);
            continue;
        }
        let y = (x & mask) as usize;
        assert!(guard[y / 64] >> (y % 64) & 1 == 0);
        let b = whole[y];
        assert_eq!(e & mask, b & mask);
        assert_eq!(
            e >> bits,
            base + ((x >> bits) - S) * WIDTH + ((b >> bits) - S)
        );
        total += 1;
        c.overlap += (edges[y] >> bits >= base) as usize;
    }
    assert_eq!(total, c.offered);
}
fn sample(fs: &[Frag<'_>], m: usize, step: usize) -> Vec<u32> {
    let mut index = vec![u32::MAX; m.div_ceil(step) + 1];
    for (i, &f) in fs.iter().enumerate() {
        if f.len() >= GROUP && fits(f.code) {
            let l = (f.lo as usize).div_ceil(step);
            let h = (f.end() as usize).div_ceil(step);
            index[l..h].fill(i as u32);
        }
    }
    index
}
fn anchors(m: usize, mark: u32) -> Vec<u64> {
    let mut v = vec![0; m.div_ceil(64)];
    for i in 0..96 {
        let j = (mark as usize + i * m / 96) % m;
        v[j / 64] |= 1u64 << (j % 64);
    }
    v
}
#[allow(clippy::too_many_arguments)]
#[inline(never)]
fn issue<const STEP: usize, const LINE: bool>(
    edges: &mut [u32],
    fs: &[Frag<'_>],
    index: &[u32],
    guard: &[u64],
    base: u32,
    bits: u32,
    c: &mut Counts,
) {
    let mut cur = 0;
    let mut previous = usize::MAX;
    for &f in fs {
        let n = f.len();
        let pack = f.hi | (f.code << bits);
        let dst = &mut edges[f.lo as usize..][..n];
        if n < GROUP || !fits(f.code) {
            outq::fill_fwd_overlap(dst, f.src, pack);
            continue;
        }
        if STEP == 0 && previous != f.code as usize {
            previous = f.code as usize;
            cur = 0
        }
        let prefix = n / GROUP * GROUP;
        for i in (0..prefix).step_by(GROUP) {
            let y = f.target(i) as usize;
            let z = f.target(i + GROUP - 1) as usize;
            let no = if STEP == 0 {
                // Increasing local inquiries on an already sorted target list.
                while cur < index.len() && fs[index[cur] as usize].end() as usize <= y {
                    cur += 1;
                    if cfg!(audit) {
                        c.compare += 1
                    }
                }
                index.get(cur).copied().unwrap_or(u32::MAX)
            } else {
                index[y.div_ceil(STEP)]
            };
            let d = &mut dst[i..i + GROUP];
            if let Some(&g) = fs.get(no as usize) {
                if g.lo as usize <= y && z < g.end() as usize {
                    let line = |v: usize| (g.src.as_ptr() as usize + 2 * (v - g.lo as usize)) >> 6;
                    let same = line(y) == line(z);
                    if cfg!(audit) {
                        c.certified += GROUP;
                        c.one_line += GROUP * same as usize;
                        c.contiguous += GROUP * usize::from(z == y + GROUP - 1);
                    }
                    if !LINE || same {
                        if cfg!(audit) {
                            c.selected += GROUP;
                        }
                        let tag = ((base + (f.code - S) * WIDTH + g.code - S) << bits) | g.hi;
                        for j in 0..GROUP {
                            let r = f.target(i + j) as usize;
                            let skip = guard[r / 64] >> (r % 64) & 1 == 0;
                            let next = g.target(r - g.lo as usize);
                            d[j] = if skip { tag | next } else { pack | r as u32 };
                            if cfg!(audit) {
                                c.offered += skip as usize;
                                c.anchor_veto += (!skip) as usize;
                            }
                        }
                        continue;
                    }
                }
            }
            outq::fill_fwd_overlap(d, &f.src[2 * i..2 * (i + GROUP)], pack);
        }
        if prefix < n {
            outq::fill_fwd_overlap(&mut dst[prefix..], &f.src[2 * prefix..], pack);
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
    let mut fs = Vec::with_capacity(o.bands.len() + m / C + 1024);
    let mut k = 0;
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
            let mut lo = b.dst();
            q.fragments(span, |src, hi| {
                fs.push(Frag {
                    src,
                    hi,
                    lo,
                    code: b.code(),
                    band: k,
                });
                lo += src.len() as u32 / 2;
            });
        }
    }
    let split = tick();
    if cfg!(audit) {
        census(m, &fs, &mut c);
    }
    let index = match mode {
        4 => Vec::new(),
        5 => sample(&fs, m, 64),
        6 => fs
            .iter()
            .enumerate()
            .filter(|(_, f)| f.len() >= GROUP && fits(f.code))
            .map(|(i, _)| i as u32)
            .collect(),
        _ => sample(&fs, m, 8),
    };
    if mode == 1 {
        std::hint::black_box(&index);
    }
    let dir = tick();
    let augment = !matches!(mode, 1 | 4);
    let guard = if augment {
        anchors(m, mark)
    } else {
        Vec::new()
    };
    let protected = tick();
    let edges = &mut o.edges[..m];
    match mode {
        1 | 4 => {
            for &f in &fs {
                outq::fill_fwd_overlap(
                    &mut edges[f.lo as usize..f.end() as usize],
                    f.src,
                    f.hi | (f.code << bits),
                );
            }
        }
        2 => issue::<8, false>(edges, &fs, &index, &guard, base, bits, &mut c),
        3 => issue::<8, true>(edges, &fs, &index, &guard, base, bits, &mut c),
        5 => issue::<64, false>(edges, &fs, &index, &guard, base, bits, &mut c),
        6 => issue::<0, false>(edges, &fs, &index, &guard, base, bits, &mut c),
        _ => unreachable!(),
    }
    let filled = tick();
    if cfg!(audit) {
        c.frags = fs.len();
        c.direntries = index.len();
        c.targets = fs
            .iter()
            .filter(|f| f.len() >= GROUP && fits(f.code))
            .count();
        c.dirbytes = index.len() * 4;
        c.fragbytes = fs.len() * std::mem::size_of::<Frag>();
        c.anchorbytes = guard.len() * 8;
        c.peak_frags = fs.capacity() * std::mem::size_of::<Frag>();
        c.peak_dir = index.capacity() * 4;
        c.peak_anchor = guard.capacity() * 8;
        verify(edges, &fs, base, bits, &guard, &mut c);
    }
    drop(fs);
    drop(guard);
    drop(index);
    if augment {
        extend(o)
    }
    let done = tick();
    if cfg!(meter) {
        c.frags_ns = delta(start, split);
        c.dir_ns = delta(split, dir);
        c.guard_ns = delta(dir, protected);
        c.fill_ns = delta(protected, filled);
        c.extend_ns = delta(filled, done);
        c.wire_ns = delta(start, done);
    }
    c.add();
    true
}
