//! Memory-only research overlay. The oracle is for an identified corpus only.
#![forbid(unsafe_code)]
use crate::{
    crc,
    rle::{find_runs, Run},
    ErrorKind, Kernels,
};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
    sync::{Mutex, OnceLock},
};
type Key = (u32, usize, u32);
type Index = BTreeMap<Key, Box<[u32]>>;
static INDEX: OnceLock<Index> = OnceLock::new();
static LEARN: Mutex<Index> = Mutex::new(BTreeMap::new());
static MODE: AtomicUsize = AtomicUsize::new(0);
pub fn set(mode: usize) {
    MODE.store(mode, Relaxed)
}
pub fn freeze() -> (usize, usize) {
    let map = std::mem::take(&mut *LEARN.lock().unwrap());
    let sizes = (map.len(), map.values().map(|v| v.len()).sum());
    INDEX.set(map).unwrap();
    sizes
}
#[derive(Clone, Debug, Default)]
pub struct Counts {
    pub blocks: usize,
    pub bytes: usize,
    pub queries: usize,
    pub hits: usize,
    pub spill: usize,
    pub runs: usize,
    pub read: usize,
    pub moved: usize,
    pub fills: usize,
    pub retries: usize,
    pub evac: usize,
    pub peak: usize,
    pub drift: usize,
}
static REPORT: Mutex<Option<Counts>> = Mutex::new(None);
pub fn report() -> Counts {
    REPORT.lock().unwrap().take().unwrap_or_default()
}
impl Counts {
    fn publish(&self) {
        if !cfg!(audit) {
            return;
        }
        let mut g = REPORT.lock().unwrap();
        let a = g.get_or_insert_with(Counts::default);
        macro_rules! sum {($($f:ident),*)=>{$(a.$f+=self.$f;)*}}
        sum!(blocks, bytes, queries, hits, spill, runs, read, moved, fills, retries, evac);
        a.peak = a.peak.max(self.peak);
        a.drift = a.drift.max(self.drift);
    }
}
pub(crate) enum Status {
    Idle,
    Ready(Key, Kernels, usize),
    Finished(Result<u32, ErrorKind>),
    Retry,
}
thread_local! {static S:RefCell<Status>=const{RefCell::new(Status::Idle)};}
fn put(x: Status) {
    S.with(|s| *s.borrow_mut() = x)
}
pub(crate) fn take() -> Status {
    S.with(|s| s.replace(Status::Idle))
}
pub(crate) fn start(crc: u32, n: usize, p: u32, k: Kernels) {
    let mode = MODE.load(Relaxed);
    if mode != 0 {
        put(Status::Ready((crc, n, p), k, mode))
    }
}
pub(crate) fn begin() -> Option<Cursor> {
    let Status::Ready(key, k, mode) = take() else {
        return None;
    };
    let given = if mode == 2 {
        Some(&INDEX.get().unwrap().get(&key).unwrap()[..])
    } else {
        None
    };
    Some(Cursor {
        key,
        k,
        given,
        learn: mode == 1,
        local: vec![],
        found: vec![],
        batch: match mode {
            4 => 4096,
            5 => 8192,
            6 => 16384,
            7 => 32768,
            8 => 65536,
            _ => 0,
        },
        at: 0,
        raw: 0,
        d: 0,
        check: 0,
        crc: !0u32,
        c: Counts::default(),
    })
}
pub(crate) struct Cursor {
    key: Key,
    k: Kernels,
    given: Option<&'static [u32]>,
    learn: bool,
    local: Vec<u32>,
    found: Vec<Run>,
    batch: usize,
    at: usize,
    raw: usize,
    d: usize,
    check: usize,
    crc: u32,
    c: Counts,
}
impl Cursor {
    pub(crate) fn ceiling(&self, n: usize) -> usize {
        self.d + (n - self.raw)
    }
    pub(crate) fn retry(&mut self) -> bool {
        self.c.retries += 1;
        self.c.publish();
        put(Status::Retry);
        true
    }
    pub(crate) fn complete(&mut self, out: &mut Vec<u8>, mut d: usize, n: usize) -> bool {
        if self.raw + (d - self.d) != n {
            return self.retry();
        }
        if !self.page(out, &mut d, None, n, true) {
            return self.retry();
        }
        if self.learn {
            let mut g = LEARN.lock().unwrap();
            let values = std::mem::take(&mut self.local).into_boxed_slice();
            if let Some(old) = g.get(&self.key) {
                assert_eq!(*old, values)
            } else {
                g.insert(self.key, values);
            }
        }
        if let Some(remaining) = self.given {
            assert!(remaining.is_empty())
        }
        out.truncate(d);
        self.c.blocks = 1;
        self.c.bytes = n;
        self.c.publish();
        put(Status::Finished(Ok(!self.crc)));
        true
    }
    // 'at' is the first uncommitted byte, d the head of the next writes.
    // raw,d register their pre/post expansion coordinates at the previous call.
    pub(crate) fn page(
        &mut self,
        out: &mut Vec<u8>,
        d: &mut usize,
        top: Option<usize>,
        n: usize,
        last: bool,
    ) -> bool {
        if !last && *d - self.at < self.batch {
            return true;
        }
        let raw = self.raw + (*d - self.d);
        if raw > n {
            return false;
        }
        let at = self.at;
        let offset = raw - (*d - at);
        let data = &out[at..*d];
        if cfg!(audit) {
            self.c.queries += 1;
            if top.is_none() {
                self.c.evac += *d - self.d
            }
            self.c.peak = self.c.peak.max(data.len());
        }
        let mut used = 0;
        let runs = &mut self.found;
        if let Some(mut positions) = self.given {
            runs.clear();
            while let Some((&p, t)) = positions.split_first() {
                let p = p as usize;
                if p + 5 > raw {
                    break;
                }
                let i = p - offset;
                runs.push((i as u32, data[i], data[i + 4]));
                positions = t;
                used += 1;
            }
        } else {
            if cfg!(audit) {
                self.c.read += data.len()
            }
            // An unterminated quartet is carried, and at true EOF replayed
            // through stock to preserve both the error and its precedence.
            if find_runs(data, runs, self.k).is_err() && last {
                return false;
            }
        }
        self.raw = raw;
        self.d = *d;
        let mut carry = if last { 0 } else { data.len().min(4) };
        if let Some(&(first, _, _)) = runs.first() {
            let (mut excess, mut shift) = (0isize, 0isize);
            for &(_, _, e) in runs.iter() {
                excess += e as isize - 1;
                shift = shift.max(excess)
            }
            let shift = shift as usize;
            let end = *d + shift;
            if top.is_some_and(|limit| end > limit) {
                if cfg!(audit) {
                    self.c.spill += 1
                }
                return true;
            }
            if cfg!(audit) {
                self.c.hits += 1;
                self.c.runs += runs.len()
            }
            if self.learn {
                for &(i, _, _) in runs.iter() {
                    self.local.push((offset + i as usize) as u32)
                }
            }
            if let Some(t) = self.given {
                self.given = Some(&t[used..])
            }
            let first = at + first as usize;
            if shift != 0 {
                if out.len() < end {
                    out.reserve_exact(end - out.len());
                    out.resize(end, 0)
                }
                out.copy_within(first..*d, first + shift);
                if cfg!(audit) {
                    self.c.moved += *d - first
                }
            }
            let (mut src, mut dst) = (first + shift, first);
            for &(j, b, c) in runs.iter() {
                let next = at + shift + j as usize;
                if src != dst && src < next {
                    out.copy_within(src..next, dst);
                    if cfg!(audit) {
                        self.c.moved += next - src
                    }
                }
                dst += next - src;
                let m = c as usize + 4;
                out[dst..dst + m].fill(b);
                if cfg!(audit) {
                    self.c.fills += m
                }
                src = next + 5;
                dst += m;
            }
            if src != dst && src < end {
                out.copy_within(src..end, dst);
                if cfg!(audit) {
                    self.c.moved += end - src
                }
            }
            carry = carry.min(end - src);
            *d = dst + (end - src);
            self.d = *d;
            if cfg!(audit) {
                self.c.drift = self.c.drift.max(d.saturating_sub(raw))
            }
        }
        self.at = *d - carry;
        if last || (!cfg!(late) && self.at - self.check >= 8192) {
            self.crc = crc::update_with(self.crc, &out[self.check..self.at], self.k);
            self.check = self.at;
        }
        true
    }
}

#[cfg(audit)]
pub(crate) fn count_stock(n: usize, shift: usize, runs: &[Run]) {
    let mut c = Counts::default();
    c.blocks = 1;
    c.bytes = n;
    c.runs = runs.len();
    c.drift = shift;
    let first = runs[0].0 as usize;
    if shift > 0 {
        c.moved = n - first
    }
    let (mut src, mut dst) = (first + shift, first);
    for &(j, _, count) in runs {
        let at = j as usize + shift;
        if src != dst {
            c.moved += at - src
        }
        dst += at - src + 4 + count as usize;
        src = at + 5;
        c.fills += 4 + count as usize;
    }
    if src != dst {
        c.moved += n + shift - src
    }
    c.publish()
}
