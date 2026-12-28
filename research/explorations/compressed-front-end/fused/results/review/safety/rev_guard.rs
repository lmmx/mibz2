//! rev_guard WORKERS,.. SEED COPIES FILE.. : whole files and damaged copies through the direct route, every buffer of 32 bytes or more between closed
//! pages at addresses that are never used again. AT_START, FILLED, PANIC=site:countdown from the environment. Compared with the serial decoder.
use mibz2::placed::contiguous::decode_direct_within;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::*};
extern "C" { fn mmap(a: *mut u8, n: usize, p: i32, f: i32, d: i32, o: i64) -> *mut u8; }
const PAGE: usize = 4096;
const ARENA: usize = 1 << 45;
static FROM: AtomicUsize = AtomicUsize::new(0);
static USED: AtomicUsize = AtomicUsize::new(0);
static ON: AtomicUsize = AtomicUsize::new(0);
static START: AtomicUsize = AtomicUsize::new(0);
static FILL: AtomicUsize = AtomicUsize::new(0);
struct G;
fn ours(p: *mut u8) -> bool { let f = FROM.load(Relaxed); f != 0 && (p as usize).wrapping_sub(f) < ARENA }
unsafe impl GlobalAlloc for G {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if ON.load(Relaxed) == 0 || l.size() < 32 || l.align() > PAGE { return System.alloc(l) }
        let n = l.size().next_multiple_of(PAGE);
        let at = USED.fetch_add(n + PAGE, Relaxed);
        if at + n + PAGE > ARENA { std::process::abort() }
        let at = (FROM.load(Relaxed) + PAGE + at) as *mut u8;
        if mmap(at, n, 3, 0x4032, -1, 0) != at { return std::ptr::null_mut() }
        let f = FILL.load(Relaxed);
        if f != 0 && l.size() < 1 << 24 { at.write_bytes(f as u8, n) }
        if START.load(Relaxed) == 1 { at } else { at.add((n - l.size()) / l.align() * l.align()) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        if ON.load(Relaxed) == 0 || l.size() < 32 || l.align() > PAGE { return System.alloc_zeroed(l) }
        let p = self.alloc(l);
        if !p.is_null() && FILL.load(Relaxed) != 0 && l.size() < 1 << 24 { p.write_bytes(0, l.size()) }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        if !ours(p) { return System.dealloc(p, l) }
        let at = (p as usize / PAGE * PAGE) as *mut u8;
        mmap(at, l.size().next_multiple_of(PAGE), 0, 0x4032, -1, 0);
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let q = self.alloc(Layout::from_size_align_unchecked(n, l.align()));
        if !q.is_null() { std::ptr::copy_nonoverlapping(p, q, n.min(l.size())); self.dealloc(p, l); }
        q
    }
}
#[global_allocator]
static A: G = G;
fn env(n: &str) -> usize { std::env::var(n).ok().and_then(|v| v.parse().ok()).unwrap_or(0) }
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    START.store(env("AT_START"), SeqCst);
    FILL.store(env("FILLED"), SeqCst);
    unsafe { FROM.store(mmap(std::ptr::null_mut(), ARENA, 0, 0x4022, -1, 0) as usize, SeqCst) };
    assert!(FROM.load(SeqCst) as isize != -1);
    let mut x = a[1].parse::<u64>().unwrap();
    let mut rng = |n: usize| { x = x.wrapping_mul(0xD129_1123_4567_89AD).wrapping_add(0x1234_5678_9ABC_DEF1); ((x >> 32) as usize * n.max(1)) >> 32 };
    #[cfg(trip)]
    { std::panic::set_hook(Box::new(|_| {})); }
    let (mut ok, mut bad, mut fell) = (0, 0, 0);
    for f in &a[3..] {
        let whole = std::fs::read(f).unwrap();
        let magics: Vec<usize> = (0..whole.len().saturating_sub(6)).filter(|&i| whole[i..].starts_with(b"1AY&SY")).collect();
        for i in 0..=a[2].parse::<usize>().unwrap() {
            let mut d = whole.clone();
            if i > 0 {
                match rng(5) {
                    0 => d.truncate(rng(whole.len()) + 1),
                    1 => { let at = magics.get(rng(magics.len())).copied().unwrap_or(4); d.truncate((at + rng(3000)).min(whole.len())) }
                    2 => { let at = magics.get(rng(magics.len())).copied().unwrap_or(4); for _ in 0..=rng(3) { let k = (at + rng(3000)).min(d.len() - 1); d[k] ^= 1 << rng(8) } }
                    3 => { let at = rng(d.len().saturating_sub(6)); if d.len() > 12 { d[at..at + 6].copy_from_slice(b"1AY&SY") } }
                    _ => for _ in 0..=rng(3) { let k = rng(d.len()); d[k] ^= 1 << rng(8) },
                }
            }
            let want = mibz2::decode_parallel(&d, 1);
            for w in a[0].split(',').map(|w| w.parse::<usize>().unwrap()) {
                #[cfg(trip)]
                { mibz2::rev_trip::set(env("PANIC"), env("AFTER") + i % 3); }
                ON.store(usize::from(env("OFF") == 0), SeqCst);
                let got = { let d = d.clone().into_boxed_slice(); decode_direct_within(&d, w, usize::MAX, usize::MAX) };
                ON.store(0, SeqCst);
                #[cfg(trip)]
                { bad += 0 * mibz2::rev_trip::hits(); }
                match (&got, &want) {
                    (Ok((g, by)), Ok(w)) => { assert!(g == w, "{f} {i}: other bytes"); ok += 1; fell += usize::from(*by) }
                    (Err(g), Err(w)) => { assert_eq!(g, w, "{f} {i}: other error"); bad += 1 }
                    _ => panic!("{f} {i} workers {w}: {:?} for {:?}", got.as_ref().map(|x| x.0.len()), want.as_ref().map(|x| x.len())),
                }
            }
        }
    }
    #[cfg(trip)]
    println!("panics planted and met: {}", mibz2::rev_trip::hits());
    println!("{ok} sound ({fell} by the fallback), {bad} refused alike; {} MB asked for", USED.load(SeqCst) >> 20);
}
