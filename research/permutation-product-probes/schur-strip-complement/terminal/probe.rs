//! Compiled only in the isolated source archive produced by stage.py.
#![forbid(unsafe_code)]
use super::*;
use std::{
    cell::RefCell,
    sync::atomic::{AtomicU8, Ordering},
    time::Instant,
};

pub(super) static MODE: AtomicU8 = AtomicU8::new(0);
// 0 shipped, 1 safe flat, 2 splice, plus 4 in the untimed oracle.
const TERMINAL: u32 = 1 << 31;
#[derive(Default)]
struct Count {
    puts: usize,
    bytes: usize,
    final_puts: usize,
    final_bytes: usize,
    pairs: usize,
    saved: usize,
    stores: usize,
    avoided: usize,
    stop: usize,
    cuts: usize,
    cut_bytes: usize,
    tags: usize,
}
thread_local! {
    static COUNT: RefCell<Count> = RefCell::default();
    static NS: RefCell<Vec<u128>> = RefCell::default();
    static WORDS: RefCell<Vec<Vec<u8>>> = RefCell::default();
}
pub(super) fn elapsed(ns: u128) {
    NS.with_borrow_mut(|v| v.push(ns));
}
pub(super) fn record(k: &Kernel, mode: u8) {
    let mut block = Vec::new();
    for b in &k.bands {
        let i = b.code() as usize;
        block.extend_from_slice(&b.0.to_le_bytes());
        let word = if k.lens[i] == LONG {
            crate::open::long_word(&k.inline16[i], &k.spelling)
        } else {
            &k.inline16[i][..k.lens[i] as usize]
        };
        block.extend_from_slice(&(word.len() as u32).to_le_bytes());
        block.extend_from_slice(word);
    }
    WORDS.with_borrow_mut(|v| v.push(block));
    if mode == 6 {
        let c = COUNT.take();
        println!(
            "block {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {}",
            NS.with_borrow(Vec::len),
            c.puts,
            c.bytes,
            c.final_puts,
            c.final_bytes,
            c.pairs,
            c.saved,
            c.stores,
            c.avoided,
            c.stop,
            c.cuts,
            c.cut_bytes,
            c.tags,
            k.bands.len(),
            k.spelling.len(),
            k.edges.capacity() * 4
        );
    }
}

// Mirrors the shipped BM8 vector spans, including the overlapping last chunk.
fn stores(n: usize) -> usize {
    if n <= 32 {
        32
    } else {
        32 * (1 + n / 32)
    }
}
#[inline(always)]
fn copy(v: &mut [u8], a: usize, p: usize, n: usize) {
    let mut part = |d| {
        let buf: [u8; 32] = v[a + d..a + d + 32].try_into().unwrap();
        v[p + d..p + d + 32].copy_from_slice(&buf);
    };
    if n <= 32 {
        part(0);
    } else {
        let mut i = 0;
        while i + 32 <= n {
            part(i);
            i += 32;
        }
        part(n - 32);
    }
}
#[inline(always)]
fn join<const PAIR: bool, const AUDIT: bool>(
    t: &mut FlatSlice<'_>,
    x: u32,
    y: u32,
    last: bool,
) -> u32 {
    if x == 0 || y == 0 {
        return x | y;
    }
    let (a, m) = t.get(x);
    let (b, n) = t.get(y);
    let total = m + n;
    let splice = PAIR && last && total >= 33;
    if AUDIT {
        COUNT.with_borrow_mut(|c| {
            c.puts += 1;
            c.bytes += total;
            c.stores += stores(m) + stores(n);
            if last {
                c.final_puts += 1;
                c.final_bytes += total;
            }
            if splice {
                c.pairs += 1;
                c.saved += total;
                c.avoided += stores(m) + stores(n);
            }
        });
    }
    if splice {
        let p = t.stop;
        if p + 8 > t.limit {
            return t.fail();
        }
        t.v[p..p + 4].copy_from_slice(&x.to_le_bytes());
        t.v[p + 4..p + 8].copy_from_slice(&y.to_le_bytes());
        t.stop += 8;
        return p as u32;
    }
    let prefix = if total >= FLAT_ESC { 4 } else { 0 };
    let p = t.stop + prefix;
    if p + total > t.limit {
        return t.fail();
    }
    if prefix != 0 {
        t.v[t.stop..p].copy_from_slice(&(total as u32).to_le_bytes());
    }
    copy(t.v, a, p, m);
    copy(t.v, b, p + m, n);
    t.stop = p + total;
    ((total.min(FLAT_ESC) as u32) << 19) | p as u32
}

#[inline(never)]
pub(super) fn eliminate<L: Links, const PAIR: bool, const AUDIT: bool>(
    e: &mut FlatSliceElim<'_, '_, L>,
    remaining: &mut u32,
    steps: &mut usize,
) {
    while *remaining > 0 && !e.tape.failed {
        let (x, y) = (L::prev(e.a, 0, 0), L::prev(e.a, 0, 1));
        let (ax, by) = (e.width(x), e.width(y));
        let (a, b) = if PAIR {
            (ax & !TERMINAL, by & !TERMINAL)
        } else {
            (ax, by)
        };
        let w = a.min(b);
        assert!(w > 0 && w <= *remaining);
        *remaining -= w;
        *steps += 1;
        if x == y {
            e.pop_tail(x, 0);
            e.pop_tail(y, 1);
            continue;
        }
        let (u, v) = (e.word(x), e.word(y));
        let tx = PAIR && (ax & TERMINAL != 0 || u == 0);
        let ty = PAIR && (by & TERMINAL != 0 || v == 0);
        if AUDIT {
            assert!(u == 0 || u >> 19 != 0);
            assert!(v == 0 || v >> 19 != 0);
        }
        let word = join::<PAIR, AUDIT>(&mut e.tape, u, v, tx && ty);
        let flag = if tx ^ ty { TERMINAL } else { 0 };
        if a <= b {
            e.pop_tail(x, 0);
            e.insert(y, x, 0);
            if a == b {
                e.cut(y, 0);
                e.pop_tail(y, 1);
            } else {
                e.set_width(y, by - w);
            }
            e.set_word(x, word);
            if PAIR {
                e.set_width(x, w | flag);
            }
        } else {
            e.pop_tail(y, 1);
            e.insert(x, y, 1);
            e.set_width(x, ax - w);
            e.set_word(y, word);
            if PAIR {
                e.set_width(y, w | flag);
            }
        }
        if AUDIT && PAIR {
            COUNT.with_borrow_mut(|c| c.tags += 1);
        }
    }
    if AUDIT {
        COUNT.with_borrow_mut(|c| c.stop = e.tape.stop);
    }
}

#[inline]
pub(super) fn pair(t: &FlatSlice<'_>, p: usize) -> [(usize, usize); 2] {
    [p, p + 4].map(|j| t.get(u32::from_le_bytes(t.v[j..j + 4].try_into().unwrap())))
}

pub(super) fn band(n: usize) {
    COUNT.with_borrow_mut(|c| {
        c.cuts += 1;
        c.cut_bytes += n;
    });
}

pub fn driver() {
    let mut args = std::env::args().skip(1);
    let mut data = std::fs::read(args.next().unwrap()).unwrap();
    let expected = std::fs::read(args.next().unwrap()).unwrap();
    let mut words = Vec::new();
    let mut errors = Vec::new();
    for mode in 4..7 {
        NS.with_borrow_mut(Vec::clear);
        MODE.store(mode, Ordering::Relaxed);
        assert_eq!(mibz2::decode(&data).unwrap(), expected);
        assert_eq!(NS.with_borrow(Vec::len), 233);
        let now = WORDS.take();
        if mode == 4 {
            words = now;
        } else {
            assert!(words == now);
        }
        MODE.store(mode - 4, Ordering::Relaxed);
        let truncated = mibz2::decode(&data[..data.len() - 10]).unwrap_err();
        data[10] ^= 1;
        let crc = mibz2::decode(&data).unwrap_err();
        data[10] ^= 1;
        let err = vec![format!("{truncated:?}"), format!("{crc:?}")];
        if mode == 4 {
            errors = err;
        } else {
            assert_eq!(errors, err);
        }
    }
    println!("verified {errors:?}");
    if args.next().as_deref() != Some("measure") {
        return;
    }
    for r in 0..10 {
        for i in 0..3 {
            let mode = (i + r) % 3;
            MODE.store(mode, Ordering::Relaxed);
            NS.with_borrow_mut(Vec::clear);
            let start = Instant::now();
            let output = mibz2::decode(&data).unwrap();
            let wall = start.elapsed().as_nanos();
            assert_eq!(output, expected);
            NS.with_borrow(|ns| {
                assert_eq!(ns.len(), 233);
                println!(
                    "time {r} {mode} {wall} {} {}",
                    ns.iter().sum::<u128>(),
                    ns[117..].iter().sum::<u128>()
                );
            });
        }
    }
}
