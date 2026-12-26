//! Marks at the ends of a worker's stages, added to a copy of a decoder by `mark.py`.
//!
//! A stage is a guard at the top of its function: it names the stage until the function returns,
//! then the one before it again. What no guard covers is the pool's. A mark is a client request to
//! Callgrind (dump the counts since the last one under the name of the stage that ends) or a one-byte
//! store that the tracer knows, and nothing otherwise. For one worker only.
use std::sync::atomic::{AtomicU32, AtomicU8, AtomicUsize, Ordering::Relaxed};

pub const NAMES: [&str; 10] = [
    "none\0", "huffman\0", "front\0", "constructor\0", "wiring\0", "edit\0", "walk\0", "finish\0", "pool\0", "inverse\0",
];
const POOL: u32 = 8;
static PAD: [AtomicU8; 256] = [const { AtomicU8::new(0) }; 256];
/// 0 off, 1 Callgrind, 2 trace
static MODE: AtomicU32 = AtomicU32::new(0);
static NOW: AtomicU32 = AtomicU32::new(POOL);
/// Added to a mark in the trace: 100 while the warm-up runs
static PLUS: AtomicU32 = AtomicU32::new(0);
static FROM: AtomicUsize = AtomicUsize::new(0);
static TO: AtomicUsize = AtomicUsize::new(usize::MAX);
static SEEN: [AtomicUsize; 2] = [const { AtomicUsize::new(usize::MAX) }; 2];

/// The request `a[0]` to the Valgrind tool; does nothing outside Valgrind
#[inline(never)]
fn request(a: [usize; 6]) -> usize {
    let mut r = 0usize;
    // SAFETY: valgrind.h's sequence for amd64: four rotations of rdi by 128 bits together and an
    // exchange of rbx with itself. Valgrind reads the six words at rax and may write rdx.
    unsafe {
        std::arch::asm!("rol rdi, 3", "rol rdi, 13", "rol rdi, 61", "rol rdi, 51", "xchg rbx, rbx",
            in("rax") a.as_ptr(), inout("rdx") r, options(nostack));
    }
    r
}
const CT: usize = (b'C' as usize) << 24 | (b'T' as usize) << 16;
const CF: usize = (b'C' as usize) << 24 | (b'F' as usize) << 16;

fn dump(name: &str) {
    request([CT + 3, name.as_ptr() as usize, 0, 0, 0, 0]);
}

#[inline(never)]
fn turn(from: u32, to: u32) {
    match MODE.load(Relaxed) {
        1 => dump(NAMES[from as usize]),
        2 => PAD[(to + PLUS.load(Relaxed)) as usize].store(1, Relaxed),
        _ => {}
    }
}

pub struct Stage(u32);
#[inline(never)]
pub fn stage(id: u32) -> Stage {
    let was = NOW.swap(id, Relaxed);
    if was != id {
        turn(was, id);
    }
    Stage(was)
}
impl Drop for Stage {
    #[inline(never)]
    fn drop(&mut self) {
        let was = NOW.swap(self.0, Relaxed);
        if was != self.0 {
            turn(was, self.0);
        }
    }
}

/// Count blocks `from..to` of those the pool is given; the ones before `from` warm the caches
pub fn arm(from: usize, to: usize) {
    FROM.store(from, Relaxed);
    TO.store(to, Relaxed);
    let mode = match std::env::var("METER").as_deref() {
        Ok("count") => 1,
        Ok("trace") => 2,
        _ => 0,
    };
    if mode == 2 {
        let maps = std::fs::read_to_string("/proc/self/maps").unwrap();
        let pad = PAD.as_ptr() as usize;
        std::fs::write(std::env::var_os("CFE_TRACE").unwrap(), format!("{pad}\n{maps}end\n")).unwrap();
        request([CF, pad, 0, 0, 0, 0]);
        PLUS.store(100, Relaxed);
    }
    if mode == 1 {
        request([CT + 4, 0, 0, 0, 0, 0]);
    }
    MODE.store(mode, Relaxed);
    NOW.store(POOL, Relaxed);
    turn(POOL, POOL);
}

/// The pool is asked for work: block `next` is the next to plan and `front` the next to write. Where
/// they are the same one worker holds nothing, and there the count begins and ends.
#[inline(never)]
pub fn at(next: usize, front: usize, failed: &mut bool) {
    if next != front {
        return;
    }
    if SEEN[0].load(Relaxed) == usize::MAX {
        if front < FROM.load(Relaxed) {
            return;
        }
        SEEN[0].store(front, Relaxed);
        if MODE.load(Relaxed) == 1 {
            dump("begin\0");
        }
        PLUS.store(0, Relaxed);
        if MODE.load(Relaxed) == 2 {
            turn(POOL, POOL);
        }
    } else if front >= TO.load(Relaxed) && SEEN[1].load(Relaxed) == usize::MAX {
        SEEN[1].store(front, Relaxed);
        turn(POOL, 0);
        if MODE.swap(0, Relaxed) == 1 {
            dump("end\0");
            request([CT + 5, 0, 0, 0, 0, 0]);
        }
        PLUS.store(0, Relaxed);
        PAD[0].store(1, Relaxed);
        *failed = true;
    }
}

/// The first block counted and the first one not: they must be the ones asked for
pub fn counted() -> (usize, usize) {
    (SEEN[0].load(Relaxed), SEEN[1].load(Relaxed))
}
