//! usage: guard CASES SEED: the fill, the counts and the scan for RLE1's runs on made blocks whose records, table, bytes and list of runs are
//! allocated to the byte, with a page that may not be touched behind them, and in every other case before them (then the end is up to 63
//! bytes from the page)
use cfe_ordinary::{admit, fours, rows};
use mibz2::cfe::{find_runs_from, within_cap, Records};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
use std::sync::Mutex;

extern "C" {
    fn mmap(at: *mut u8, len: usize, prot: i32, flags: i32, fd: i32, off: i64) -> *mut u8;
    fn mprotect(at: *mut u8, len: usize, prot: i32) -> i32;
    fn munmap(at: *mut u8, len: usize) -> i32;
}

/// 0 the system's allocator, 1 a page behind, 2 a page before
static HOW: AtomicU8 = AtomicU8::new(0);
static OURS: Mutex<[(usize, usize, usize); 16]> = Mutex::new([(0, 0, 0); 16]);
struct Guarded;
const PAGE: usize = 4096;

// SAFETY: blocks of their own pages, at the alignment asked for (at most 64), given back whole
unsafe impl GlobalAlloc for Guarded {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let how = HOW.load(Relaxed);
        if how == 0 || l.size() == 0 {
            return System.alloc(l);
        }
        let body = l.size().div_ceil(PAGE) * PAGE;
        let base = mmap(std::ptr::null_mut(), body + 2 * PAGE, 3, 0x22, -1, 0);
        assert!(base as isize != -1);
        assert_eq!(mprotect(base, PAGE, 0) | mprotect(base.add(PAGE + body), PAGE, 0), 0);
        let at = if how == 1 { base.add(PAGE + (body - l.size()) / l.align() * l.align()) } else { base.add(PAGE) };
        let mut ours = OURS.lock().unwrap();
        *ours.iter_mut().find(|x| x.0 == 0).unwrap() = (at as usize, base as usize, body + 2 * PAGE);
        at
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        let mut ours = OURS.lock().unwrap();
        if let Some(x) = ours.iter_mut().find(|x| x.0 == p as usize) {
            munmap(x.1 as *mut u8, x.2);
            *x = (0, 0, 0);
            return;
        }
        drop(ours);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Guarded = Guarded;

fn main() {
    let a: Vec<usize> = std::env::args().skip(1).map(|x| x.parse().unwrap()).collect();
    let mut x = 0x9E37_79B9_7F4A_7C15u64 ^ a[1] as u64;
    let mut below = |n: u64| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 9) % n
    };
    let mut r = Records::default();
    let mut rows = 0;
    for case in 0..a[0] {
        let want = 1 + below([70, 700, 4200, 20_000][case % 4]) as usize;
        let (bytes, most) = (1 + below(256), 1 + below(127));
        let mut v: Vec<u16> = Vec::new();
        let mut n = 0;
        while n < want {
            let w = (1 + below(most) as usize).min(want - n);
            v.push((below(bytes) as u16) << 8 | w as u16);
            n += w;
        }
        r.made(&v);
        rows += n;
        let next = r.next();
        let p = below(n as u64) as u32;
        HOW.store(1 + (case / 4 % 2) as u8, Relaxed);
        let exact = Vec::from(&v[..]).into_boxed_slice();
        let mut out = Vec::new();
        // SAFETY: records as a front leaves them; the CPU has AVX2
        let (count, over) = unsafe {
            rows::fill(&exact, n as u32, next, &mut out);
            (admit::count(&exact, n as u32 / 4, 100), admit::surely_over(&exact, n as u32 / 4))
        };
        HOW.store(0, Relaxed);
        assert!(out == r.fill(), "case {case}");
        // (only a block with no byte twice in a row is the count's)
        if v.windows(2).all(|x| x[0] >> 8 != x[1] >> 8 || x[0] & 255 == 127) {
            let scan = within_cap(&exact, p, n as u32 / 4, 100);
            assert!(count.map_or(true, |x| x == scan) && !(over && scan), "case {case}");
        }
        drop((out, exact));
        // bytes in runs of 1 to 9, so that there are many places with four equal ones, some in a run already; and a stretch with none,
        // so that both forms of the scan come to the block's end
        let size = below([140, 700, 8200, 20_000][case % 4]) as usize;
        let mut v: Vec<u8> = Vec::new();
        let (from, to) = (below(size as u64 + 1) as usize, below(2 * size as u64 + 1) as usize);
        while v.len() < size {
            if (from..to).contains(&v.len()) {
                v.push(v.len() as u8);
                continue;
            }
            // runs of just four with a count and a byte of their own after them: no place of the list is dropped
            if case % 3 == 0 {
                v.extend([1, 1, 1, 1, 2, 3]);
                continue;
            }
            let c = below(bytes.min(4)) as u8;
            v.extend(std::iter::repeat(c).take(1 + below(9) as usize));
        }
        v.truncate(size);
        let mut scalar = Vec::new();
        let end = find_runs_from(&v, &mut scalar, 0);
        HOW.store(1 + (case / 4 % 2) as u8, Relaxed);
        let exact = Vec::from(&v[..]).into_boxed_slice();
        let mut found = Vec::new();
        // SAFETY: the CPU has AVX2, BMI1 and POPCNT
        let from = unsafe { fours::find(&exact, &mut found) };
        HOW.store(0, Relaxed);
        assert!(find_runs_from(&exact, &mut found, from) == end && found == scalar, "case {case}: the runs");
        drop((found, exact));
    }
    println!("{} cases, {rows} rows, none touched a page beyond", a[0]);
}
