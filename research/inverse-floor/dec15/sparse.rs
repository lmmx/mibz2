//! Sparse search on existing one-lap command bands. Research-only overlay.
#![forbid(unsafe_code)]
use super::{long_slot, long_word, Kernel, INLINE, LONG};
use crate::{rle, Kernels};
use std::{
    cell::Cell,
    collections::BTreeMap,
    sync::{
        atomic::{AtomicUsize, Ordering::Relaxed},
        Mutex, OnceLock,
    },
};

type Key = (u32, usize, u32);
#[derive(Debug, Default, PartialEq, Eq, Clone, Copy, Ord, PartialOrd)]
struct Hit {
    row: u32,
    j: u32,
    letter: u8,
}
type Index = BTreeMap<Key, Box<[Hit]>>;
static HINTS: OnceLock<Index> = OnceLock::new();
static TRAIN: Mutex<Index> = Mutex::new(BTreeMap::new());
static MODE: AtomicUsize = AtomicUsize::new(0);
thread_local! {
 static BLOCK:Cell<Option<(Key,Kernels,usize)>>=const{Cell::new(None)};
 static SKIP:Cell<bool>=const{Cell::new(false)};
}
pub fn set(m: usize) {
    MODE.store(m, Relaxed)
}
pub fn freeze() -> (usize, usize) {
    let map = std::mem::take(&mut *TRAIN.lock().unwrap());
    let counts = (map.len(), map.values().map(|v| v.len()).sum());
    HINTS.set(map).unwrap();
    counts
}
pub(crate) fn start(crc: u32, n: usize, p: u32, k: Kernels) {
    let m = MODE.load(Relaxed);
    BLOCK.with(|s| s.set((m != 0).then_some(((crc, n, p), k, m))));
}
pub(crate) fn finish() -> bool {
    BLOCK.with(|s| s.set(None));
    SKIP.with(|s| s.replace(false))
}

#[derive(Default, Clone, Debug)]
pub struct Counts {
    attempted: usize,
    ok: usize,
    covered: usize,
    final_bytes: usize,
    bands: usize,
    scans: usize,
    edge: usize,
    comparisons: usize,
    direct: usize,
    interior: usize,
    hits: usize,
    edits: usize,
    readword: usize,
    extra: usize,
    declined: [usize; 10],
    search_ns: usize,
    prepare_ns: usize,
}
static TOTAL: Mutex<Option<Counts>> = Mutex::new(None);
pub fn report() -> Counts {
    TOTAL.lock().unwrap().take().unwrap_or_default()
}
impl Counts {
    fn note(&mut self, ok: usize) {
        if !cfg!(audit) {
            return;
        }
        if ok != 0 {
            self.declined[ok] += 1
        }
        let mut g = TOTAL.lock().unwrap();
        let a = g.get_or_insert_with(Counts::default);
        macro_rules! add{($($f:ident),*)=>{$(a.$f+=self.$f;)*}}
        add!(
            attempted,
            ok,
            covered,
            final_bytes,
            bands,
            scans,
            edge,
            comparisons,
            direct,
            interior,
            hits,
            edits,
            readword,
            extra,
            search_ns,
            prepare_ns
        );
        for (x, y) in a.declined.iter_mut().zip(self.declined) {
            *x += y
        }
    }
}
#[inline(always)]
fn word(o: &Kernel, code: u32) -> &[u8] {
    let i = code as usize;
    let n = o.lens[i];
    if n == LONG {
        long_word(&o.inline16[i], &o.spelling)
    } else {
        &o.inline16[i][..n as usize]
    }
}
struct Query<'a> {
    o: &'a Kernel,
    bits: u32,
    mask: u32,
    k: Kernels,
    v: Vec<Hit>,
    c: &'a mut Counts,
}
impl Query<'_> {
    #[inline(always)]
    fn edge(&mut self, x: u32) -> u32 {
        if cfg!(audit) {
            self.c.edge += 1
        }
        self.o.edges[x as usize]
    }
    fn at(&mut self, mut x: u32, mut j: usize, a: u8) -> Hit {
        loop {
            let e = self.edge(x);
            let len = word(self.o, e >> self.bits).len();
            if j < len {
                return Hit {
                    row: x,
                    j: j as u32,
                    letter: a,
                };
            }
            j -= len;
            x = e & self.mask;
        }
    }
    fn cmp(&mut self, mut x: u32, a: u8, mut n: usize) -> i32 {
        if cfg!(audit) {
            self.c.comparisons += 1
        }
        loop {
            let e = self.edge(x);
            let w = word(self.o, e >> self.bits);
            let d = w.len().min(n);
            for &b in &w[..d] {
                if b != a {
                    return b as i32 - a as i32;
                }
            }
            n -= d;
            if n == 0 {
                return 0;
            }
            x = e & self.mask;
        }
    }
    #[inline(always)]
    fn test(&mut self, x: u32, a: u8, k: usize) -> i32 {
        let y = self.edge(x) & self.mask;
        self.cmp(y, a, k)
    }
    // Consecutive sources for this word map to increasing endpoint ranks.
    fn cross(&mut self, l: u32, h: u32, a: u8, k: usize) {
        let mut i = l;
        if k > 0 {
            let t = self.test(l, a, k);
            if t > 0 {
                return;
            }
            if t < 0 {
                if h - l == 1 || self.test(h - 1, a, k) < 0 {
                    return;
                }
                let mut j = h - 1;
                i += 1;
                while i < j {
                    let mid = (i + j) / 2;
                    if self.test(mid, a, k) < 0 {
                        i = mid + 1
                    } else {
                        j = mid
                    }
                }
            }
        }
        while i < h {
            let y = self.edge(i) & self.mask;
            if k != 0 && self.cmp(y, a, k) != 0 {
                break;
            }
            let hit = self.at(y, k, a);
            self.v.push(hit);
            i += 1;
        }
    }
    fn interval(&self, i: usize) -> (u32, u32) {
        let b = self.o.bands[i];
        let left = if i == 0 { 0 } else { self.o.bands[i - 1].end() };
        (b.dst(), b.dst() + b.end() - left)
    }
    // Across all bands of the same last byte the endpoints stay sorted.
    fn group(&mut self, mut i: usize, end: usize, a: u8) {
        let mut j = end;
        while i < j {
            let mid = (i + j) / 2;
            let (_, h) = self.interval(mid);
            if self.test(h - 1, a, 3) < 0 {
                i = mid + 1
            } else {
                j = mid
            }
        }
        while i < end {
            let (l, h) = self.interval(i);
            if self.test(l, a, 3) > 0 {
                break;
            }
            self.cross(l, h, a, 3);
            i += 1;
        }
    }
    fn collect(&mut self, n: usize) -> Result<(), usize> {
        let mut mass = 0usize;
        let mut last = 0;
        let mut start = 0;
        if cfg!(audit) {
            self.c.bands += self.o.bands.len()
        }
        let mut runs = vec![];
        for i in 0..self.o.bands.len() {
            let (l, h) = self.interval(i);
            let w = word(self.o, self.o.bands[i].code());
            let d = w.len();
            mass += d * (h - l) as usize;
            let a = w[d - 1];
            if a != last {
                if i > 0 {
                    self.group(start, i, last)
                }
                start = i;
                last = a;
            }
            if d < 2 {
                continue;
            }
            for j in 2..=d.min(4) {
                if w[d - j] != a {
                    break;
                }
                self.cross(l, h, a, 4 - j);
            }
            if d >= 5 {
                if cfg!(audit) {
                    self.c.scans += d
                }
                // Non-overlapping matches suffice: any skipped overlap
                // implicates an already reported candidate, checked below.
                let _ = rle::find_runs(w, &mut runs, self.k);
                for &(j, b, _) in &runs {
                    for row in l..h {
                        self.v.push(Hit {
                            row,
                            j: j + 4,
                            letter: b,
                        });
                        if cfg!(audit) {
                            self.c.interior += 1
                        }
                    }
                }
            }
        }
        self.group(start, self.o.bands.len(), last);
        if mass != n {
            return Err(1);
        }
        Ok(())
    }
    fn guard(&mut self, mark: u32) -> Result<(), usize> {
        // Conservative on all cyclic seams, also at the virtual end.
        for j in 0..4 {
            let p = self.at(mark, j, 0);
            if self
                .v
                .binary_search_by_key(&(p.row, p.j), |h| (h.row, h.j))
                .is_ok()
            {
                return Err(2);
            }
        }
        for i in 0..self.v.len() {
            let Hit {
                row: x,
                j,
                letter: a,
            } = self.v[i];
            let e = self.edge(x);
            let w = word(self.o, e >> self.bits);
            let c = w[j as usize];
            if c == a {
                return Err(3);
            }
            // A disjoint but next-door quartet would start at the count.
            let t = self.at(x, j as usize + 1, 0);
            if t.j == 0 {
                if self.cmp(t.row, c, 3) == 0 {
                    return Err(3);
                }
            } else {
                let r = &w[t.j as usize..];
                let d = 3.min(r.len());
                if r[..d].iter().all(|&b| b == c)
                    && (d == 3 || self.cmp(e & self.mask, c, 3 - d) == 0)
                {
                    return Err(3);
                }
            }
        }
        Ok(())
    }
}

struct Patch {
    revert: Vec<(usize, u32)>,
    codes: usize,
    base: usize,
    n: usize,
}
impl Patch {
    fn restore(&self, o: &mut Kernel) {
        for &(row, e) in &self.revert {
            o.edges[row] = e
        }
        o.lens.truncate(self.codes);
        o.inline16.truncate(self.codes);
        o.spelling.truncate(self.base);
    }
    fn edit(
        &mut self,
        o: &mut Kernel,
        hits: &[Hit],
        bits: u32,
        c: &mut Counts,
    ) -> Result<(), usize> {
        let stop = (u32::MAX >> bits).min(u16::MAX as u32) as usize;
        let mut buf = vec![];
        let mut i = 0;
        while i < hits.len() {
            if o.lens.len() >= stop {
                return Err(4);
            }
            let x = hits[i].row as usize;
            let e = o.edges[x];
            let w = word(o, e >> bits);
            let mut j = 0;
            buf.clear();
            while i < hits.len() && hits[i].row as usize == x {
                let h = hits[i];
                let p = h.j as usize;
                buf.extend_from_slice(&w[j..p]);
                buf.resize(buf.len() + w[p] as usize, h.letter);
                j = p + 1;
                i += 1;
            }
            buf.extend_from_slice(&w[j..]);
            self.n = self.n + buf.len() - w.len();
            if cfg!(audit) {
                c.readword += w.len();
                c.extra += buf.len();
                c.edits += 1
            }
            let code = o.lens.len();
            let (len, slot) = if buf.len() <= INLINE {
                let mut slot = [0; INLINE];
                slot[..buf.len()].copy_from_slice(&buf);
                (buf.len() as u8, slot)
            } else {
                let from = o.spelling.len();
                o.spelling.extend_from_slice(&buf);
                (LONG, long_slot(from as u32, o.spelling.len() as u32))
            };
            o.lens.push(len);
            o.inline16.push(slot);
            self.revert.push((x, e));
            o.edges[x] = ((code as u32) << bits) | (e & ((1 << bits) - 1));
        }
        Ok(())
    }
}
pub(super) fn apply(
    o: &mut Kernel,
    n: usize,
    m: usize,
    mark: u32,
    bits: u32,
    out: &mut Vec<u8>,
) -> bool {
    let Some((key, k, mode)) = BLOCK.with(Cell::take) else {
        return false;
    };
    if o.predecessor.is_some() || !o.extra.is_empty() || n < 5 || m < 96 {
        return false;
    }
    let mut c = Counts {
        attempted: 1,
        ..Counts::default()
    };
    let start = cfg!(audit).then(std::time::Instant::now);
    let mut patch = Patch {
        revert: vec![],
        codes: o.lens.len(),
        base: o.spelling.len(),
        n,
    };
    let mut find = || -> Result<(), usize> {
        let mut q = Query {
            o,
            bits,
            mask: (1 << bits) - 1,
            k,
            v: vec![],
            c: &mut c,
        };
        if mode == 2 {
            let Some(v) = HINTS.get().unwrap().get(&key) else {
                return Err(9);
            };
            q.v.extend_from_slice(v);
        } else {
            q.collect(n)?;
            q.v.sort_unstable();
            q.guard(mark)?;
            if mode == 1 {
                let mut g = TRAIN.lock().unwrap();
                if let Some(v) = g.get(&key) {
                    assert_eq!(&v[..], q.v)
                } else {
                    g.insert(key, q.v.clone().into_boxed_slice());
                }
            }
        }
        if let Some(t) = start {
            q.c.search_ns = t.elapsed().as_nanos() as usize
        }
        if cfg!(audit) {
            q.c.hits = q.v.len()
        }
        let hits = q.v;
        patch.edit(o, &hits, bits, &mut c)?;
        if patch.n > 2 * n {
            return Err(6);
        }
        Ok(())
    };
    let a = find();
    if let Some(t) = start {
        c.prepare_ns = t.elapsed().as_nanos() as usize
    }
    if let Err(reason) = a {
        patch.restore(o);
        c.note(reason);
        return false;
    }
    if !o.tour.try_walk(
        &mut o.edges[..m],
        true,
        mark,
        bits,
        &o.inline16,
        &o.lens,
        &o.spelling,
        patch.n,
        out,
    ) {
        patch.restore(o);
        c.note(5);
        return false;
    }
    c.ok = 1;
    c.covered = n;
    c.final_bytes = patch.n;
    c.note(0);
    // Consumed edges are dead; discard only the temporary dictionary suffix.
    o.lens.truncate(patch.codes);
    o.inline16.truncate(patch.codes);
    o.spelling.truncate(patch.base);
    SKIP.with(|s| s.set(true));
    true
}
