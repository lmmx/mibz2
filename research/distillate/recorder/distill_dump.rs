//! (throwaway worktree only; research/distillate/recorder) Dumps the inputs and the result of
//! Open's walk for the blocks a driver selects. Copied into a worktree's `src/` by `patch.py`;
//! never part of the repository's own `src/`. The hooks only read: none changes control flow.
//!
//! Dump layout (little-endian), one file per walked block:
//!   b"MZWALK02"
//!   u32 n, m, mark, bits, has_pred, pred
//!   u64 ptr_edges, ptr_extra, ptr_spelling, ptr_inline16, ptr_lens, ptr_out, cap_out
//!   u64 len + [u32]  edges[..m] before the walk
//!   u64 len + [u32]  extra
//!   u64 len + [u8]   spelling (the long words)
//!   u64 len + [u8]   inline16, 16 bytes a slot
//!   u64 len + [u8]   lens (widths)
//!   u64 len + [u8]   out before the walk (its contents and length)
//!   u32 outcome (0 not applied, 1 finished, 2 retry from runs), u32 crc
//!   u64 ptr_out, cap_out, ptr_next_page, cap_next_page   after the walk
//!   u64 len + [u8]   out after the walk
use std::collections::HashMap;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

/// Blocks to dump, by their stored CRC, and the file each goes to
static TARGETS: Mutex<Option<HashMap<u32, PathBuf>>> = Mutex::new(None);
thread_local! { static CURRENT: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) }; }

/// The driver names the blocks to dump (stored CRC to file)
pub fn set_targets(t: HashMap<u32, PathBuf>) {
    *TARGETS.lock().unwrap() = Some(t);
}

/// `decode_owned`'s hook: the block this thread decodes now
pub(crate) fn current(crc: u32) {
    CURRENT.with(|c| c.set(Some(crc)));
    if target().is_some() {
        marker(0);
    }
}

fn target() -> Option<PathBuf> {
    let crc = CURRENT.with(|c| c.get())?;
    TARGETS.lock().unwrap().as_ref()?.get(&crc).cloned()
}

/// Marker stores for an address-trace recorder (Valgrind Lackey): a store to `MARKS[8 k]` marks
/// event `k` on a target block: 0 its decode starts, 1 its walk starts, 2 its walk ends. Each
/// marker has its own cache line.
#[repr(align(64))]
pub struct Marks(pub [std::sync::atomic::AtomicU64; 24]);
pub static MARKS: Marks = Marks([const { std::sync::atomic::AtomicU64::new(0) }; 24]);

/// the address of marker `k`
pub fn mark_addr(k: usize) -> usize {
    &MARKS.0[8 * k] as *const _ as usize
}

#[inline(never)]
pub fn marker(k: usize) {
    MARKS.0[8 * k].fetch_add(1, std::sync::atomic::Ordering::SeqCst);
}

/// When set, the hook marks but writes no dump (for traced runs)
pub static MARK_ONLY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// When set, the hook writes no dump and times each target walk instead (`TIMES`)
pub static TIMING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// (stored CRC, walk nanoseconds), one entry per timed walk
pub static TIMES: Mutex<Vec<(u32, u64)>> = Mutex::new(Vec::new());

pub struct Pending(Option<Vec<u8>>, Option<std::time::Instant>);

fn put_slice(b: &mut Vec<u8>, bytes: &[u8]) {
    b.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
    b.extend_from_slice(bytes);
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn before(
    n: usize,
    m: usize,
    mark: u32,
    bits: u32,
    pred: Option<u32>,
    edges: &[u32],
    extra: &[u32],
    spelling: &[u8],
    inline16: &[[u8; 16]],
    lens: &[u8],
    out: &Vec<u8>,
) -> Pending {
    if target().is_none() {
        return Pending(None, None);
    }
    if TIMING.load(std::sync::atomic::Ordering::Relaxed) {
        // the last thing before the walk
        return Pending(None, Some(std::time::Instant::now()));
    }
    if MARK_ONLY.load(std::sync::atomic::Ordering::Relaxed) {
        marker(1);
        return Pending(Some(Vec::new()), None);
    }
    let mut b = Vec::with_capacity(16 * m + out.len() + spelling.len() + 16 * inline16.len());
    b.extend_from_slice(b"MZWALK02");
    for v in [n as u32, m as u32, mark, bits, pred.is_some() as u32, pred.unwrap_or(0)] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    for v in [
        edges.as_ptr() as u64,
        extra.as_ptr() as u64,
        spelling.as_ptr() as u64,
        inline16.as_ptr() as u64,
        lens.as_ptr() as u64,
        out.as_ptr() as u64,
        out.capacity() as u64,
    ] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    let e: Vec<u8> = edges.iter().flat_map(|x| x.to_le_bytes()).collect();
    put_slice(&mut b, &e);
    let x: Vec<u8> = extra.iter().flat_map(|x| x.to_le_bytes()).collect();
    put_slice(&mut b, &x);
    put_slice(&mut b, spelling);
    let s: Vec<u8> = inline16.iter().flat_map(|x| x.iter().copied()).collect();
    put_slice(&mut b, &s);
    put_slice(&mut b, lens);
    put_slice(&mut b, out);
    marker(1);
    Pending(Some(b), None)
}

pub(crate) fn after(p: Pending, outcome: u32, crc: u32, out: &Vec<u8>, next_page: (u64, u64)) {
    if let Some(t) = p.1 {
        let ns = t.elapsed().as_nanos() as u64;
        let c = CURRENT.with(|c| c.get()).unwrap_or(0);
        TIMES.lock().unwrap().push((c, ns));
        return;
    }
    let _ = crc;
    let Some(mut b) = p.0 else { return };
    marker(2);
    if MARK_ONLY.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let Some(path) = target() else { return };
    b.extend_from_slice(&outcome.to_le_bytes());
    b.extend_from_slice(&crc.to_le_bytes());
    for v in [out.as_ptr() as u64, out.capacity() as u64, next_page.0, next_page.1] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    put_slice(&mut b, out);
    std::fs::File::create(&path).unwrap().write_all(&b).unwrap();
}
