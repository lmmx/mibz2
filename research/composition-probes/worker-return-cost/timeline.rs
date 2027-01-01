// Diagnostic only. Save a worker's events at thread exit, emit after ab stops timing.
#![forbid(unsafe_code)]
use std::{cell::RefCell, sync::{Mutex, OnceLock}, time::Instant};
type Event = (u64, u64, &'static str, u64);
static START: OnceLock<Instant> = OnceLock::new();
static ALL: Mutex<Vec<(String, Vec<Event>)>> = Mutex::new(Vec::new());
struct Log(String, Vec<Event>);
impl Drop for Log {
    fn drop(&mut self) {
        ALL.lock().unwrap().push((self.0.clone(), std::mem::take(&mut self.1)));
    }
}
thread_local! {
    static BUF: RefCell<Log> = RefCell::new(Log(
        std::thread::current().name().unwrap_or("?").to_owned(), Vec::with_capacity(4096)));
}
#[inline(never)]
pub fn stamp(kind: &'static str, arg: u64) {
    BUF.with(|b| {
        let ns = START.get_or_init(Instant::now).elapsed().as_nanos() as u64;
        b.borrow_mut().1.push((ns, crate::trace::thread_cpu_ns(), kind, arg));
    });
}
pub fn dump() {
    use std::io::Write;
    let mut f = std::io::BufWriter::new(std::io::stderr().lock());
    let mut send = |name: &str, events: &[Event]| {
        for (t, c, k, arg) in events {
            writeln!(f, "{name} {t} {c} {k} {arg}").unwrap();
        }
    };
    for (name, events) in ALL.lock().unwrap().iter() { send(name, events); }
    BUF.with(|b| send(&b.borrow().0, &b.borrow().1));
}
