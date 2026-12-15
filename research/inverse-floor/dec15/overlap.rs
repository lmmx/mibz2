//! A stopping rule, independent of which other shortcuts exist.
//! This is isolated oracle code for trusted workloads only.
#![forbid(unsafe_code)]
#[cfg(not(window))]
use super::INLINE;
use super::{emit, Kernel};
#[cfg(window)]
pub(super) mod window;
use std::{
    cell::Cell,
    collections::BTreeMap,
    sync::{
        atomic::{AtomicUsize, Ordering::Relaxed},
        Mutex, OnceLock,
    },
};
type Key = (u32, usize, u32);
type Index = BTreeMap<Key, (Box<[u32]>, Box<[u32]>)>;
static HINTS: OnceLock<Index> = OnceLock::new();
static TRAIN: Mutex<Index> = Mutex::new(BTreeMap::new());
static MODE: AtomicUsize = AtomicUsize::new(0);
thread_local! {
    static BLOCK:Cell<Option<(Key,usize)>>=const{Cell::new(None)};
    static LIVE:Cell<bool>=const{Cell::new(false)};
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
    used: usize,
    m: usize,
    active: usize,
    joined: usize,
    spec: usize,
    ok: usize,
    no: usize,
    prep_ns: usize,
    chase_ns: usize,
    spell_ns: usize,
    extend_ns: usize,
}
static COUNTS: Mutex<Option<Counts>> = Mutex::new(None);
pub fn report() -> Counts {
    COUNTS.lock().unwrap().take().unwrap_or_default()
}
pub(super) fn given(links: &mut [u32]) -> bool {
    let Some((key, mode)) = BLOCK.with(Cell::get) else {
        return false;
    };
    if mode != 2 && mode != 4 {
        return false;
    }
    let Some((ordinary, extended)) = HINTS.get().unwrap().get(&key) else {
        return false;
    };
    links.copy_from_slice(if mode == 4 { ordinary } else { extended });
    true
}
const S: u32 = if cfg!(short) { 45 } else { 43 };
const LOG: u32 = if cfg!(short) { 5 } else { 6 };
const WIDTH: u32 = 1 << LOG;
const SLOTS: usize = (WIDTH * WIDTH) as usize;
fn extend(o: &mut Kernel) {
    let z = o.lens.len();
    #[cfg(window)]
    window::append(&mut o.inline16);
    #[cfg(not(window))]
    {
        o.inline16.reserve(SLOTS);
        for a in S..S + WIDTH {
            for b in S..S + WIDTH {
                let mut pair = [0; INLINE];
                pair[0] = a as u8;
                pair[1] = b as u8;
                o.inline16.push(pair);
            }
        }
    }
    o.lens.resize(z + SLOTS, 2);
}
pub(super) fn walk(
    o: &mut Kernel,
    n: usize,
    m: usize,
    mark: u32,
    bits: u32,
    out: &mut Vec<u8>,
) -> bool {
    let Some((_key, mode)) = BLOCK.with(Cell::get) else {
        return false;
    };
    let stop = (u32::MAX >> bits).min(u16::MAX as u32);
    if mode == 4
        || m < 96
        || o.lens.len() + SLOTS > stop as usize
        || o.predecessor.is_some()
        || !o.extra.is_empty()
    {
        return false;
    }
    let old = o.lens.len();
    let start = cfg!(audit).then(std::time::Instant::now);
    extend(o);
    if let Some(t) = start {
        let ns = t.elapsed().as_nanos() as usize;
        let mut all = COUNTS.lock().unwrap();
        all.get_or_insert_with(Counts::default).extend_ns += ns;
    }
    LIVE.with(|s| s.set(true));
    let ok = o.tour.try_walk(
        &mut o.edges[..m],
        true,
        mark,
        bits,
        &o.inline16,
        &o.lens,
        &o.spelling,
        n,
        out,
    );
    LIVE.with(|s| s.set(false));
    if !ok {
        emit(
            &o.edges[..m],
            &[],
            &o.spelling,
            &o.inline16,
            &o.lens,
            n,
            mark,
            bits,
            out,
        );
    }
    o.lens.truncate(old);
    o.inline16.truncate(old);
    if cfg!(audit) {
        let mut all = COUNTS.lock().unwrap();
        let s = all.get_or_insert_with(Counts::default);
        s.used += 1;
        s.m += m;
        if ok {
            s.ok += 1
        } else {
            s.no += 1
        }
    }
    true
}
pub(super) fn accepted(taken: usize, m: usize) -> bool {
    if cfg!(audit) {
        let mut all = COUNTS.lock().unwrap();
        all.get_or_insert_with(Counts::default).active += taken;
    }
    taken == m || LIVE.with(Cell::get)
}
// Called just AFTER the anchor stoppers replace the initial words.
#[inline(never)]
pub(super) fn prepend(
    links: &mut [u32],
    at: &[usize; 96],
    initial: &[u32; 96],
    bits: u32,
    limit: usize,
) {
    if !LIVE.with(Cell::get) {
        return;
    }
    let (key, mode) = BLOCK.with(Cell::get).unwrap();
    if mode == 2 {
        return;
    }
    let capture = |links: &[u32]| {
        let mut copy = links.to_vec().into_boxed_slice();
        for (&a, &e) in at.iter().zip(initial) {
            copy[a] = e
        }
        copy
    };
    let original = (mode == 1).then(|| capture(links));
    let start = cfg!(audit).then(std::time::Instant::now);
    let base = (limit - SLOTS) as u32;
    let mask = (1 << bits) - 1;
    let (mut joined, mut spec) = (0, 0);
    for i in 0..links.len() {
        let x = links[i];
        let y = links[(x & mask) as usize];
        let a = (x >> bits).wrapping_sub(S);
        let b = (y >> bits).wrapping_sub(S);
        let join = (a | b) < WIDTH;
        // Ineligible rows are selected away. Arithmetic is modular there.
        #[cfg(window)]
        let w = (base.wrapping_add(window::pair(a, b)) << bits) | (y & mask);
        #[cfg(not(window))]
        let w = (base.wrapping_sub(S).wrapping_add(a << LOG) << bits).wrapping_add(y);
        if cfg!(audit) {
            joined += join as usize;
            spec += ((y >> bits) >= base) as usize
        }
        links[i] = if join { w } else { x };
    }
    if let Some(t) = start {
        let ns = t.elapsed().as_nanos() as usize;
        let mut all = COUNTS.lock().unwrap();
        let s = all.get_or_insert_with(Counts::default);
        s.joined += joined;
        s.spec += spec;
        s.prep_ns += ns;
    }
    if let Some(x) = original {
        let y = capture(links);
        let mut map = TRAIN.lock().unwrap();
        if let Some(old) = map.get(&key) {
            assert_eq!(old.0, x);
            assert_eq!(old.1, y)
        } else {
            map.insert(key, (x, y));
        }
    }
}

#[cfg(audit)]
pub(super) fn phases(a: std::time::Instant, b: std::time::Instant) {
    let c = std::time::Instant::now();
    let mut all = COUNTS.lock().unwrap();
    let s = all.get_or_insert_with(Counts::default);
    s.chase_ns += (b - a).as_nanos() as usize;
    s.spell_ns += (c - b).as_nanos() as usize;
}
