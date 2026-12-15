//! Bypass a locally independent subset while writing the link table.
//! No extra mapping from old to new ranks. Isolated research build only.
#![forbid(unsafe_code)]
use super::{outq, Kernel, INLINE};
use std::{
    cell::Cell,
    collections::BTreeMap,
    sync::{
        atomic::{AtomicUsize, Ordering::Relaxed},
        Mutex, OnceLock,
    },
};

type Key = (u32, usize, u32);
type Index = BTreeMap<Key, (Box<[u32]>, usize)>;
static HINTS: OnceLock<Index> = OnceLock::new();
static TRAIN: Mutex<Index> = Mutex::new(BTreeMap::new());
static MODE: AtomicUsize = AtomicUsize::new(0);
thread_local! {
    static BLOCK:Cell<Option<(Key,usize)>>=const{Cell::new(None)};
}
pub fn set(m: usize) {
    MODE.store(m, Relaxed)
}
pub fn freeze() -> (usize, usize) {
    let map = std::mem::take(&mut *TRAIN.lock().unwrap());
    let counts = (map.len(), map.values().map(|(x, _)| x.len()).sum());
    HINTS.set(map).unwrap();
    counts
}
pub(crate) fn start(crc: u32, n: usize, p: u32) {
    let m = MODE.load(Relaxed);
    BLOCK.with(|s| s.set((m != 0).then_some(((crc, n, p), m))));
}
pub(crate) fn finish() {
    BLOCK.with(|s| s.set(None));
}
#[derive(Debug, Default)]
pub struct Counts {
    wired: usize,
    m: usize,
    delay: usize,
    fragments: usize,
    max_fragments: usize,
    heads: usize,
    hull: usize,
    omitted: usize,
    ok: usize,
    no: usize,
    wire_ns: usize,
}
static COUNTS: Mutex<Option<Counts>> = Mutex::new(None);
pub fn report() -> Counts {
    COUNTS.lock().unwrap().take().unwrap_or_default()
}
pub(super) fn tour(ok: bool) {
    if cfg!(audit) {
        let mut all = COUNTS.lock().unwrap();
        let s = all.get_or_insert_with(Counts::default);
        if ok {
            s.ok += 1
        } else {
            s.no += 1
        }
    }
}
#[derive(Clone, Copy)]
struct Fragment<'a> {
    src: &'a [u8],
    hi: u32,
    dst: u32,
    a: u32,
}
const LO: u32 = 48;
const HI: u32 = 58;
const RADIX: u32 = 128;
pub(super) const SLOTS: usize = ((HI - LO) * RADIX) as usize;
fn extend(o: &mut Kernel) {
    let z = o.lens.len();
    o.inline16.reserve(SLOTS);
    for a in LO..HI {
        for b in 0..RADIX {
            let mut pair = [0; INLINE];
            pair[0] = a as u8;
            pair[1] = b as u8;
            o.inline16.push(pair);
        }
    }
    o.lens.resize(z + SLOTS, 2);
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
    let Some((key, mode)) = BLOCK.with(Cell::get) else {
        return false;
    };
    let start = cfg!(audit).then(std::time::Instant::now);
    let stop = (u32::MAX >> bits).min(u16::MAX as u32);
    let base = o.lens.len() as u32;
    if m < 96 || base + SLOTS as u32 > stop {
        return false;
    }
    let mut later = Vec::new();
    let edges = &mut o.edges[..m];
    let (mut lo, mut hi) = (m, 0);
    let mut k = 0;
    let mut rows = 0;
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
            let dst = b.dst() as usize;
            let c = b.code();
            if !(LO..HI).contains(&c) {
                q.wire(&mut edges[dst..dst + span], c << bits);
                continue;
            }
            lo = lo.min(dst);
            hi = hi.max(dst + span);
            rows += span;
            let mut offset = dst;
            q.fragments(span, |src, hi| {
                later.push(Fragment {
                    src,
                    hi,
                    dst: offset as u32,
                    a: c,
                });
                offset += src.len() / 2;
            });
        }
    }
    let mut omitted = 0;
    let mut shielded = 0;
    if mode == 2 {
        let (grant, count) = &HINTS.get().unwrap()[&key];
        let mut x = &grant[..];
        for &f in &later {
            let n = f.src.len() / 2;
            edges[f.dst as usize..][..n].copy_from_slice(&x[..n]);
            x = &x[n..];
        }
        assert!(x.is_empty());
        omitted = *count;
    } else {
        // No missing destination outside the hull. Protect all 96 tour
        // anchors outside it. Stale values INSIDE never affect the result.
        let mut protect = [(0, 0); 96];
        for i in 0..96 {
            let at = (mark as usize + i * m / 96) % m;
            if !(lo..hi).contains(&at) {
                protect[shielded] = (at, std::mem::replace(&mut edges[at], u32::MAX));
                shielded += 1;
            }
        }
        let mask = (1 << bits) - 1;
        let span = hi.saturating_sub(lo) as u32;
        for &f in &later {
            let start = f.dst as usize;
            let headed = (base + (f.a - LO) * RADIX) << bits;
            for (i, p) in f.src.chunks_exact(2).enumerate() {
                let y = f.hi | u16::from_le_bytes([p[0], p[1]]) as u32;
                let e = edges[y as usize];
                let join = (y.wrapping_sub(lo as u32) >= span) & (e < (RADIX << bits));
                edges[start + i] = if join {
                    headed.wrapping_add(e)
                } else {
                    (f.a << bits) | y
                };
                omitted += join as usize;
                if cfg!(audit) {
                    assert!(y <= mask);
                }
            }
        }
        for &(at, e) in &protect[..shielded] {
            edges[at] = e
        }
        if mode == 1 {
            let mut v = Vec::with_capacity(rows);
            for &f in &later {
                v.extend_from_slice(&edges[f.dst as usize..][..f.src.len() / 2]);
            }
            let mut map = TRAIN.lock().unwrap();
            if let Some(old) = map.get(&key) {
                assert_eq!(old.0[..], v[..]);
                assert_eq!(old.1, omitted)
            } else {
                map.insert(key, (v.into_boxed_slice(), omitted));
            }
        }
    }
    let fragments = later.len();
    drop(later);
    if omitted != 0 {
        extend(o);
        o.tour.omitted = omitted;
    }
    if let Some(t) = start {
        let ns = t.elapsed().as_nanos() as usize;
        let mut all = COUNTS.lock().unwrap();
        let s = all.get_or_insert_with(Counts::default);
        s.wired += 1;
        s.m += m;
        s.delay += rows;
        s.fragments += fragments;
        s.max_fragments = s.max_fragments.max(fragments);
        s.heads += shielded;
        s.hull += hi.saturating_sub(lo);
        s.omitted += omitted;
        s.wire_ns += ns;
    }
    true
}
