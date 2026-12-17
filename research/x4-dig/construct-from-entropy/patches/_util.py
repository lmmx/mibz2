import pathlib
def rep(path, old, new, count=1):
    p = pathlib.Path(path); s = p.read_text()
    c = s.count(old)
    assert c == count, f"{path}: expected {count} of {old!r}, found {c}"
    p.write_text(s.replace(old, new))

TIMERS = '''
/// x4-dig staging only: per-stage thread-CPU accumulators (ns).
#[doc(hidden)]
pub static DIG: [std::sync::atomic::AtomicU64; 16] = [const { std::sync::atomic::AtomicU64::new(0) }; 16];
#[repr(C)]
struct DigTs { s: i64, ns: i64 }
extern "C" { fn clock_gettime(c: i32, t: *mut DigTs) -> i32; }
#[doc(hidden)]
#[inline(always)]
pub fn dig_now() -> u64 {
    let mut t = DigTs { s: 0, ns: 0 };
    // SAFETY: valid out-parameter; CLOCK_THREAD_CPUTIME_ID = 3.
    unsafe { clock_gettime(3, &mut t) };
    (t.s as u64) * 1_000_000_000 + t.ns as u64
}
#[doc(hidden)]
#[inline(always)]
pub fn dig_add(i: usize, t0: u64) {
    DIG[i].fetch_add(dig_now() - t0, std::sync::atomic::Ordering::Relaxed);
}
#[doc(hidden)]
pub fn dig_take() -> Vec<u64> {
    DIG.iter().map(|a| a.swap(0, std::sync::atomic::Ordering::Relaxed)).collect()
}
'''
