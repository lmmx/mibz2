//! the tracer's marks (as shipped/make.py writes them)
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed};
static PAD: [AtomicU8; 256] = [const { AtomicU8::new(0) }; 256];
static ON: AtomicBool = AtomicBool::new(false);
pub fn on() {
    let Some(file) = std::env::var_os("CFE_TRACE") else { return };
    if !ON.swap(true, Relaxed) {
        let maps = std::fs::read_to_string("/proc/self/maps").unwrap();
        std::fs::write(file, format!("{}\n{maps}end\n", PAD.as_ptr() as usize)).unwrap();
    }
}
#[inline(never)]
pub fn mark(id: usize) {
    if ON.load(Relaxed) {
        PAD[id & 255].store(1, Relaxed);
    }
}
