"""Arm U (K7 prototype): v0.5.33 with the destination registered to userfaultfd and the
deferred-tour writer spelling each block into a recycled per-thread staging buffer, CRC'd
there per tile, then installed page by page with UFFDIO_COPY (edges stored normally).
Everything else is unchanged; any other store in the range is served a zero page."""
import sys, pathlib, shutil
d = pathlib.Path(sys.argv[1]); here = pathlib.Path(__file__).parent
shutil.copy(here / "dig_uffd.rs", d / "src/dig_uffd.rs")
p = d / "src/lib.rs"; s = p.read_text()
s = s.replace("mod demand_zero;", "mod demand_zero;\nmod dig_uffd;", 1)
s += """
/// x4-dig K7 counters: pages installed by UFFDIO_COPY, faults served
#[doc(hidden)]
pub fn dig_uffd_counts() -> (usize, usize) {
    (dig_uffd::INSTALLED.load(std::sync::atomic::Ordering::Relaxed), dig_uffd::SERVED.load(std::sync::atomic::Ordering::Relaxed))
}
"""
p.write_text(s)
p = d / "src/placed/contiguous/budget.rs"; s = p.read_text()
old = """    let mut dst = crate::demand_zero::try_zeroed(shape.capacity)?;
    decode.decoders.resize_with(shape.workers, Decoder::default);
    let state = decode.epoch(State::fresh(bits.len()).rebind(&mut dst))?;
    if state.need != 0 {
        return None;
    }
    let len = shape.capacity - state.tail.len();
    drop(state);
"""
new = """    let mut dst = crate::demand_zero::try_zeroed(shape.capacity)?;
    let guard = crate::dig_uffd::register(&mut dst);
    decode.decoders.resize_with(shape.workers, Decoder::default);
    let state = decode.epoch(State::fresh(bits.len()).rebind(&mut dst))?;
    if state.need != 0 {
        return None;
    }
    let len = shape.capacity - state.tail.len();
    drop(state);
    drop(guard);
"""
assert old in s; s = s.replace(old, new, 1); p.write_text(s)
p = d / "src/open/out_tail_tour/program.rs"; s = p.read_text()
old = """    #[inline(never)]
    fn emit(&self, scratch: &[u8], dst: &mut [u8], k: Kernels) -> Option<u32> {
        let mut d = 0;"""
new = """    #[inline(never)]
    fn emit(&self, scratch: &[u8], dst: &mut [u8], k: Kernels) -> Option<u32> {
        if crate::dig_uffd::covers(dst) {
            return STAGE.with(|st| {
                let mut st = st.borrow_mut();
                if st.len() < dst.len() {
                    st.resize(dst.len(), 0);
                }
                self.emit_staged(scratch, dst, &mut st[..dst.len()], k)
            });
        }
        let mut d = 0;"""
assert old in s; s = s.replace(old, new, 1)
old = """    // Each vector store can overshoot the *committed* prefix only within"""
new = """    /// K7: `emit` into `stage` (same length as `dst`), each completed tile CRC'd hot and its
    /// whole pages installed into `dst` by the kernel; the rest at the end.
    #[inline(never)]
    fn emit_staged(&self, scratch: &[u8], dst: &mut [u8], stage: &mut [u8], k: Kernels) -> Option<u32> {
        let base = dst.as_ptr() as usize;
        let mut inst = 0usize;
        let mut d = 0;
        let mut at = 0;
        let mut sum = !0;
        for &(first, last, count) in &self.segments {
            let mut p = first;
            loop {
                let words = if p == last {
                    count as usize
                } else {
                    PAGE_CODES
                };
                let start = page_start(scratch.len(), p, U16_PAGE_BYTES);
                let raw = scratch.get(start..start + words * 2)?;
                d += self.spell(raw, stage.get_mut(d..)?)?;
                if d - at >= TILE {
                    sum = crc::update_with(sum, &stage[at..d], k);
                    at = d;
                    let to = ((base + d) & !4095).saturating_sub(base).max(inst);
                    if to > inst {
                        crate::dig_uffd::install(&mut dst[inst..to], &stage[inst..to]);
                        inst = to;
                    }
                }
                if p == last {
                    break;
                }
                p = self.arena.next_page[usize::from(p)];
            }
        }
        sum = crc::update_with(sum, &stage[at..d], k);
        if d != self.len {
            return None;
        }
        crate::dig_uffd::install(&mut dst[inst..d], &stage[inst..d]);
        Some(!sum)
    }

    // Each vector store can overshoot the *committed* prefix only within"""
assert old in s; s = s.replace(old, new, 1)
s = s.replace("use crate::{crc, Kernels};", "use crate::{crc, Kernels};\nthread_local! { static STAGE: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) }; }", 1)
p.write_text(s)
p = d / "examples/dig.rs"; s = p.read_text()
s = s.replace('println!("arm {arm}', 'eprintln!("uffd installed/served {:?}", mibz2::dig_uffd_counts());\n        println!("arm {arm}', 1)
p.write_text(s)
