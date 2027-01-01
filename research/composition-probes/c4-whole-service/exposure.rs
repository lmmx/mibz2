//! Instrumentation for the disposable trace build only. One decode per process.
#![forbid(unsafe_code)]
use crate::trace::thread_cpu_ns;
use std::{
    cell::{Cell, RefCell},
    io::Write,
    sync::{Mutex, OnceLock},
    time::Instant,
};

type Event = (u64, u64, &'static str, u64, u64, u64, u64);
type Logs = Vec<(String, Vec<Event>)>;
static START: OnceLock<Instant> = OnceLock::new();
static ALL: Mutex<Logs> = Mutex::new(Vec::new());
static OPTIONS: OnceLock<(bool, usize)> = OnceLock::new();
struct Log(String, Vec<Event>);
impl Drop for Log {
    fn drop(&mut self) {
        ALL.lock()
            .unwrap()
            .push((self.0.clone(), std::mem::take(&mut self.1)));
    }
}
thread_local! {
    static CRC: Cell<(u64,u64,u64)> = const { Cell::new((0,0,0)) };
    static LOG: RefCell<Log> = RefCell::new(Log(
        format!("{:?}",std::thread::current().id()), Vec::with_capacity(8192)));
}
pub fn init() {
    let extra = std::env::var_os("C4_EXTRA").is_some();
    let prep = std::env::var("C4_PREP")
        .ok()
        .map_or(0, |s| s.parse().unwrap());
    OPTIONS.set((extra, prep)).unwrap();
    START.set(Instant::now()).unwrap();
    mark("start", 0);
    let mut best = u64::MAX;
    for _ in 0..128 {
        let t = thread_cpu_ns();
        best = best.min(thread_cpu_ns() - t);
    }
    mark("empty", best);
}
pub fn extra() -> bool {
    OPTIONS.get().is_some_and(|o| o.0)
}
#[inline(never)]
pub fn mark(kind: &'static str, arg: u64) {
    if let Some(start) = START.get() {
        LOG.with(|l| {
            let ns = start.elapsed().as_nanos() as u64;
            let (crc, bytes, calls) = CRC.get();
            l.borrow_mut()
                .1
                .push((ns, thread_cpu_ns(), kind, arg, crc, bytes, calls));
        });
    }
}
pub fn crc(reg: u32, bytes: &[u8], k: crate::Kernels) -> u32 {
    let t = thread_cpu_ns();
    let sum = crate::crc::update_with(reg, bytes, k);
    let elapsed = thread_cpu_ns() - t;
    let (n, b, c) = CRC.get();
    CRC.set((n + elapsed, b + bytes.len() as u64, c + 1));
    sum
}
pub fn prepare(dst: &mut [u8], w: usize) {
    let Some(&(_, n)) = OPTIONS.get() else { return };
    if n == 0 {
        return;
    }
    // This length comes from the external reference, never from a decoder prediction.
    // One store to every page in the prefix, including its final partial page.
    mark("prepare", n as u64);
    let piece = n.div_ceil(w).next_multiple_of(4096);
    std::thread::scope(|scope| {
        let mut parts = dst[..n].chunks_mut(piece);
        let first = parts.next().unwrap();
        for part in parts {
            scope.spawn(move || touch(part));
        }
        touch(first);
    });
    mark("prepared", n as u64);
}
fn touch(dst: &mut [u8]) {
    mark("touch", dst.len() as u64);
    for p in dst.chunks_mut(4096) {
        p[0] = std::hint::black_box(0);
    }
    *dst.last_mut().unwrap() = std::hint::black_box(0);
    mark("touched", dst.len() as u64);
}
pub fn dump() {
    mark("return", 0);
    let mut stderr = std::io::BufWriter::new(std::io::stderr().lock());
    let mut write = |thread: &str, events: &[Event]| {
        for (ns, cpu, key, arg, crc, bytes, calls) in events {
            writeln!(
                stderr,
                "{thread} {ns} {cpu} {key} {arg} {crc} {bytes} {calls}"
            )
            .unwrap();
        }
    };
    for (thread, events) in ALL.lock().unwrap().iter() {
        write(thread, events);
    }
    LOG.with(|l| write(&l.borrow().0, &l.borrow().1));
}
