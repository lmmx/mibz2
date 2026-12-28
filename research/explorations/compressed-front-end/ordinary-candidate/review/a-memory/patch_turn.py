"""a turnstile in the pool of both copies: with it one worker runs at a time, and who is next is a draw from a seed, at the same places in both programs"""
import pathlib, sys
MOD = r'''
/// (measurement) One worker at a time, the next one drawn from a seed at fixed places of a job
#[doc(hidden)]
pub mod turn {
    use std::cell::Cell;
    use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::*};
    use std::sync::{Condvar, Mutex};
    pub static ON: AtomicBool = AtomicBool::new(false);
    pub static SEED: AtomicU64 = AtomicU64::new(1);
    /// one more than how rarely another worker is drawn: with STAY = 0 at every place
    pub static STAY: AtomicUsize = AtomicUsize::new(0);
    struct T { state: Vec<u8>, now: usize }
    static S: Mutex<T> = Mutex::new(T { state: Vec::new(), now: usize::MAX });
    static C: Condvar = Condvar::new();
    thread_local! { static ME: Cell<usize> = const { Cell::new(usize::MAX) } }
    fn draw() -> u64 {
        let mut x = SEED.load(Relaxed);
        x ^= x << 13; x ^= x >> 7; x ^= x << 17;
        SEED.store(x, Relaxed);
        x >> 11
    }
    pub fn begin(n: usize) {
        if !ON.load(Relaxed) { return }
        let mut t = S.lock().unwrap();
        t.state = vec![0; n];
        t.now = usize::MAX;
    }
    fn next(t: &mut T) {
        let alive = t.state.iter().filter(|&&x| x == 1).count();
        if alive == 0 { t.now = usize::MAX; return }
        let mut k = draw() as usize % alive;
        for (i, &x) in t.state.iter().enumerate() {
            if x == 1 { if k == 0 { t.now = i; break } k -= 1; }
        }
        C.notify_all();
    }
    pub fn enter(me: usize) {
        if !ON.load(Relaxed) { return }
        ME.with(|c| c.set(me));
        let mut t = S.lock().unwrap();
        t.state[me] = 1;
        if t.state.iter().all(|&x| x == 1) { next(&mut t) }
        while t.now != me { t = C.wait(t).unwrap() }
    }
    pub fn step(must: bool) {
        if !ON.load(Relaxed) { return }
        let me = ME.with(|c| c.get());
        if me == usize::MAX { return }
        if !must && STAY.load(Relaxed) > 0 && draw() as usize % (1 + STAY.load(Relaxed)) != 0 { return }
        let mut t = S.lock().unwrap();
        next(&mut t);
        while t.now != me { t = C.wait(t).unwrap() }
    }
    pub fn leave() {
        if !ON.load(Relaxed) { return }
        let me = ME.with(|c| c.replace(usize::MAX));
        if me == usize::MAX { return }
        let mut t = S.lock().unwrap();
        t.state[me] = 2;
        next(&mut t);
    }
}
'''
for tree in sys.argv[1:]:
    p = pathlib.Path(tree) / "src/placed/contiguous.rs"
    t = p.read_text()
    def put(a, b, n=1):
        global t
        assert t.count(a) == n, (tree, a, t.count(a)); t = t.replace(a, b)
    put("            st = self.moved.wait(st).unwrap();\n", "            if turn::ON.load(std::sync::atomic::Ordering::Relaxed) {\n                drop(st);\n                turn::step(true);\n                st = self.state.lock().unwrap();\n                continue;\n            }\n            st = self.moved.wait(st).unwrap();\n")
    put("        while let Some(job) = self.take() {\n", "        while let Some(job) = {\n            turn::step(false);\n            self.take()\n        } {\n")
    put("        let s = &mut self.scratch;\n        #[cfg(feature = \"out-scratch-flat\")]\n        if let Some(prog)", "        turn::step(false);\n        let s = &mut self.scratch;\n        #[cfg(feature = \"out-scratch-flat\")]\n        if let Some(prog)")
    put("&mut s.runs, k).ok()?;\n            if ptr as usize >= n {", "&mut s.runs, k);\n            turn::step(false);\n            let n = n.ok()?;\n            if ptr as usize >= n {")
    put("            buf.pre.reserve(n.saturating_sub(buf.pre.len()));\n", "            turn::step(false);\n            buf.pre.reserve(n.saturating_sub(buf.pre.len()));\n")
    put("                    if buf.finish(dst, k)? != stored {", "                    turn::step(false);\n                    if buf.finish(dst, k)? != stored {")
    put("        let run = |decoder: &mut Decoder| {\n", "        turn::begin(self.decoders.len());\n        let run = |me: usize, decoder: &mut Decoder| {\n            turn::enter(me);\n")
    put("                pool.cancel();\n            }\n        };\n", "                pool.cancel();\n            }\n            turn::leave();\n        };\n")
    put("            for decoder in others {\n", "            for (i, decoder) in others.iter_mut().enumerate() {\n                let run = &run;\n")
    put(".spawn_scoped(scope, || run(decoder))", ".spawn_scoped(scope, move || run(i + 1, decoder))")
    put("            run(primary);\n", "            run(0, primary);\n")
    put("#[derive(Default)]\nstruct Buffer {", MOD + "\n#[derive(Default)]\nstruct Buffer {")
    p.write_text(t)
