use std::collections::BTreeMap;
use std::sync::{
    atomic::{AtomicUsize, Ordering::Relaxed},
    Arc, Mutex,
};

static MODE: AtomicUsize = AtomicUsize::new(0);
static PERIOD: AtomicUsize = AtomicUsize::new(1);
static HITS: AtomicUsize = AtomicUsize::new(0);
pub(crate) fn mode() -> usize {
    MODE.load(Relaxed)
}
pub(crate) fn period() -> u64 {
    PERIOD.load(Relaxed) as u64
}
pub(crate) fn hit() {
    HITS.fetch_add(1, Relaxed);
}
thread_local! {pub(crate) static KEY:std::cell::Cell<u64>=const {std::cell::Cell::new(0)};}
type Supplied = Arc<(Jump<32>, Vec<u32>)>;
static TABLES: Mutex<BTreeMap<u64, Supplied>> = Mutex::new(BTreeMap::new());
pub(crate) static POSITIONS: Mutex<BTreeMap<u64, Arc<Vec<(u32, u32)>>>> =
    Mutex::new(BTreeMap::new());

#[inline(never)]
fn paid<const T: usize>(rec: &[u16], n: usize, p: u32) -> Vec<u8> {
    let base = Runs::new(rec, n);
    let jumps = Jump::<T>::make(&base);
    let ids = jumps.sample(p, n);
    jumps.write(&ids, n)
}
#[inline(never)]
pub(crate) fn expand(rec: &[u16], n: usize, p: u32, arm: usize) -> Vec<u8> {
    hit();
    match arm {
        1 => paid::<8>(rec, n, p),
        2 => paid::<32>(rec, n, p),
        8 => {
            let base = Runs::new(rec, n);
            let j = Jump::<32>::make(&base);
            let v = j.sample(p, n);
            let pre = j.write(&v, n);
            TABLES.lock().unwrap().insert(KEY.get(), Arc::new((j, v)));
            pre
        }
        3 | 4 => {
            let data = TABLES.lock().unwrap().get(&KEY.get()).unwrap().clone();
            if arm == 3 {
                data.0.write(&data.0.sample(p, n), n)
            } else {
                data.0.write(&data.1, n)
            }
        }
        _ => unreachable!(),
    }
}
/// Independent, fixed input experiments only. Supplied arms require an
/// identical corpus repeated whole and never run on damaged inputs.
pub fn select(mode: usize, bytes: usize) {
    PERIOD.store(bytes * 8, Relaxed);
    MODE.store(mode, Relaxed);
    HITS.store(0, Relaxed);
}
pub fn hits() -> usize {
    HITS.load(Relaxed)
}
#[inline(never)]
pub fn run(data: &[u8], workers: usize) -> (Result<Vec<u8>, crate::Error>, bool) {
    match crate::placed::contiguous::budget::attempt_budget(
        data,
        workers,
        crate::placed::contiguous::MAX_OUTPUT,
    ) {
        Some((out, _)) => (Ok(out), true),
        None => (
            crate::decode_parallel_shaped(
                data,
                workers,
                crate::whole::Shape::for_input(data.len()),
            ),
            false,
        ),
    }
}
