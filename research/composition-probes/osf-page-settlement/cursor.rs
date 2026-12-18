//! Experiment only. An RLE1 write address at an existing OSF page boundary.
//! All control state belongs to this call's thread. Only the frozen hints are shared.
#![forbid(unsafe_code)]
use crate::rle::{find_runs, Run};
use crate::{crc, ErrorKind, Kernels};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::{
    atomic::{AtomicU8, Ordering::Relaxed},
    Mutex, OnceLock,
};

const TARGET: usize = 8192;
const BASE: u8 = 0;
const RECORD: u8 = 1;
const WHOLE: u8 = 2;
const LOCAL: u8 = 3;
const EARN: u8 = 4;

type Key = (u32, usize, u32);
type Starts = BTreeMap<Key, Box<[u32]>>;
static MODE: AtomicU8 = AtomicU8::new(BASE);
static TRAIN: Mutex<Starts> = Mutex::new(BTreeMap::new());
static DATA: OnceLock<Starts> = OnceLock::new();

/// Called before starting any decoder threads. Hints are valid ONLY for the
/// fixed corpus, never a general credential derived from a block header.
pub fn configure(arm: &str) {
    MODE.store(
        match arm {
            "record" => RECORD,
            "base" => BASE,
            "whole" => WHOLE,
            "local" => LOCAL,
            "earn" => EARN,
            _ => panic!("unknown arm"),
        },
        Relaxed,
    )
}

/// Training is a separate untimed stock decode of the pinned file.
pub fn seal() {
    let index = std::mem::take(&mut *TRAIN.lock().unwrap());
    assert_eq!(index.len(), 233);
    assert_eq!(index.values().map(|x| x.len()).sum::<usize>(), 12026);
    DATA.set(index).unwrap()
}

pub(crate) enum Status {
    Idle,
    Ready(Key, Kernels, u8),
    Stock(Key, u8),
    Finished(u32),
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
    put(Status::Ready((crc, n, p), k, MODE.load(Relaxed)))
}

/// Reached only after the 96 anchors formed one cycle covering every
/// retained rank. A different walk remains entirely stock.
pub(crate) fn begin() -> Option<Cursor> {
    let Status::Ready(key, k, mode) = take() else {
        return None;
    };
    if mode == RECORD || mode == WHOLE {
        put(Status::Stock(key, mode));
        return None;
    }
    if mode == BASE {
        return None;
    }
    let hints = (mode == LOCAL).then(|| &DATA.get().unwrap()[&key][..]);
    Some(Cursor::new(k, hints))
}

/// The block-wide arm keeps even the stock shift, fill and CRC algorithm.
pub(crate) fn search(raw: &[u8], runs: &mut Vec<Run>, k: Kernels) -> Result<(), ErrorKind> {
    match take() {
        Status::Stock(key, RECORD) => {
            find_runs(raw, runs, k)?;
            let starts: Box<[u32]> = runs.iter().map(|r| r.0).collect();
            let mut g = TRAIN.lock().unwrap();
            if let Some(old) = g.get(&key) {
                assert_eq!(*old, starts)
            } else {
                g.insert(key, starts);
            }
            Ok(())
        }
        Status::Stock(key, WHOLE) => {
            runs.clear();
            for &p in &DATA.get().unwrap()[&key] {
                runs.push((p, raw[p as usize], raw[p as usize + 4]));
            }
            Ok(())
        }
        _ => find_runs(raw, runs, k),
    }
}

// 'at' is the first unsettled byte and also the CRC frontier. raw and
// dest are the two coordinates of the same head at the last checkpoint.
// The difference shifts the nominal end after tape evacuation.
pub(crate) struct Cursor {
    k: Kernels,
    hints: Option<&'static [u32]>,
    found: Vec<Run>,
    at: usize,
    raw: usize,
    dest: usize,
    crc: u32,
}
impl Cursor {
    fn new(k: Kernels, hints: Option<&'static [u32]>) -> Self {
        Self {
            k,
            hints,
            found: Vec::new(),
            at: 0,
            raw: 0,
            dest: 0,
            crc: !0u32,
        }
    }
    pub(crate) fn ceiling(&self, n: usize) -> usize {
        self.dest + (n - self.raw)
    }
    pub(crate) fn retry(&self) -> bool {
        put(Status::Retry);
        true
    }
    pub(crate) fn complete(&mut self, out: &mut Vec<u8>, mut d: usize, n: usize) -> bool {
        if self.raw + (d - self.dest) != n || !self.settle(out, &mut d, None, n, true) {
            return self.retry();
        }
        if let Some(t) = self.hints {
            assert!(t.is_empty())
        }
        out.truncate(d);
        put(Status::Finished(!self.crc));
        true
    }

    #[inline]
    pub(crate) fn page(
        &mut self,
        out: &mut Vec<u8>,
        d: &mut usize,
        top: Option<usize>,
        n: usize,
    ) -> bool {
        *d - self.at < TARGET || self.settle(out, d, top, n, false)
    }

    #[inline(never)]
    fn settle(
        &mut self,
        out: &mut Vec<u8>,
        d: &mut usize,
        top: Option<usize>,
        n: usize,
        last: bool,
    ) -> bool {
        let raw = self.raw + (*d - self.dest);
        if raw > n {
            return false;
        }
        let at = self.at;
        let offset = raw - (*d - at);
        let data = &out[at..*d];
        let runs = &mut self.found;
        if let Some(mut positions) = self.hints {
            runs.clear();
            while let Some((&p, t)) = positions.split_first() {
                if p as usize + 5 > raw {
                    break;
                }
                let i = p as usize - offset;
                runs.push((i as u32, data[i], data[i + 4]));
                positions = t;
            }
        } else if find_runs(data, runs, self.k).is_err() && last {
            // A quartet at the end must either acquire its true count or
            // reach the stock error path at the terminal boundary.
            return false;
        }
        self.raw = raw;
        self.dest = *d;
        let mut carry = if last { 0 } else { data.len().min(4) };
        if let Some(&(first, _, _)) = runs.first() {
            let (mut excess, mut shift) = (0isize, 0isize);
            for &(_, _, e) in runs.iter() {
                excess += e as isize - 1;
                shift = shift.max(excess)
            }
            let shift = shift as usize;
            let end = *d + shift;
            // If the correction could touch any unread page, keep the
            // uncommitted suffix and discover it again after evacuation.
            if top.is_some_and(|limit| end > limit) {
                return true;
            }
            // Bound speculative expansion, use stock staging for a large
            // positive excursion. Neither phase may clobber live links.
            if end + (n - raw) > 2 * n {
                return false;
            }
            if let Some(t) = self.hints {
                self.hints = Some(&t[runs.len()..])
            }
            let first = at + first as usize;
            if shift != 0 {
                if out.len() < end {
                    out.reserve_exact(end - out.len());
                    out.resize(end, 0)
                }
                out.copy_within(first..*d, first + shift);
            }
            let (mut src, mut dst) = (first + shift, first);
            for &(j, b, c) in runs.iter() {
                let next = at + shift + j as usize;
                if src != dst && src < next {
                    out.copy_within(src..next, dst)
                }
                dst += next - src;
                let len = c as usize + 4;
                out[dst..dst + len].fill(b);
                src = next + 5;
                dst += len;
            }
            if src != dst && src < end {
                out.copy_within(src..end, dst)
            }
            carry = carry.min(end - src);
            *d = dst + (end - src);
            self.dest = *d;
        }
        self.at = *d - carry;
        self.crc = crc::update_with(self.crc, &out[at..self.at], self.k);
        true
    }
}

#[cfg(test)]
mod tests;

pub(crate) fn after_walk(retry: &mut impl FnMut()) -> Option<u32> {
    match take() {
        Status::Finished(x) => Some(x),
        Status::Retry => {
            retry();
            None
        }
        s @ Status::Stock(..) => {
            put(s);
            None
        }
        _ => None,
    }
}

/// Transport the grant between the separate setup process and the two
/// conditional arms. Each block has a 16-byte key+length, then LE32 starts.
pub fn save(file: &std::path::Path) {
    seal();
    let mut bytes = Vec::new();
    for (&(crc, n, p), starts) in DATA.get().unwrap() {
        for &x in [crc, n as u32, p, starts.len() as u32]
            .iter()
            .chain(starts.iter())
        {
            bytes.extend_from_slice(&x.to_le_bytes())
        }
    }
    std::fs::write(file, bytes).unwrap()
}

pub fn load(file: &std::path::Path) {
    let bytes = std::fs::read(file).unwrap();
    assert_eq!(bytes.len(), 233 * 16 + 12026 * 4);
    let mut w = bytes
        .chunks_exact(4)
        .map(|x| u32::from_le_bytes(x.try_into().unwrap()));
    let mut map = Starts::new();
    for _ in 0..233 {
        let key = (
            w.next().unwrap(),
            w.next().unwrap() as usize,
            w.next().unwrap(),
        );
        let count = w.next().unwrap() as usize;
        let starts: Box<[u32]> = w.by_ref().take(count).collect();
        assert_eq!(starts.len(), count);
        assert!(map.insert(key, starts).is_none());
    }
    assert_eq!(w.next(), None);
    DATA.set(map).unwrap()
}

#[cfg(test)]
pub(crate) fn arm_once(n: usize, p: u32) {
    put(Status::Ready((0, n, p), Kernels::detect(), EARN))
}
