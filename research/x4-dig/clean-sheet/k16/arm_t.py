"""Arms H and T (K16): v0.5.33 with the destination interior advised MADV_HUGEPAGE.
H: advice only (the x4-core-ms-ledger arm, as a control on this VM).
T: advice plus the frontier: each huge page populated once, in order, ahead of the spellers
   (dig_thp.rs); the deferred-tour finish calls ensure() before spelling its interval.
P: the frontier without the advice (2 MiB spans of 4 KiB pages populated ahead): decomposes
   T into "populate ahead, once, in order" and "huge pages"."""
import sys, pathlib, shutil
d = pathlib.Path(sys.argv[1]); mode = sys.argv[2]; here = pathlib.Path(__file__).parent
shutil.copy(here / "dig_thp.rs", d / "src/dig_thp.rs")
p = d / "src/lib.rs"; s = p.read_text()
s = s.replace("mod demand_zero;", "mod demand_zero;\nmod dig_thp;", 1)
s += """
/// x4-dig K16 counters: huge pages populated by the frontier, waits
#[doc(hidden)]
pub fn dig_thp_counts() -> (usize, usize) {
    (dig_thp::POPULATED.load(std::sync::atomic::Ordering::Relaxed), dig_thp::WAITS.load(std::sync::atomic::Ordering::Relaxed))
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
new = f"""    let mut dst = crate::demand_zero::try_zeroed(shape.capacity)?;
    let guard = crate::dig_thp::arm(&mut dst, {'true' if mode in 'TP' else 'false'}, {'false' if mode == 'P' else 'true'});
    decode.decoders.resize_with(shape.workers, Decoder::default);
    let state = decode.epoch(State::fresh(bits.len()).rebind(&mut dst))?;
    if state.need != 0 {{
        return None;
    }}
    let len = shape.capacity - state.tail.len();
    drop(state);
    drop(guard);
"""
assert old in s; s = s.replace(old, new, 1); p.write_text(s)
p = d / "src/open/out_tail_tour/program.rs"; s = p.read_text()
old = """        if self.len != dst.len() {
            return None;
        }
        self.emit(scratch, dst, kernels)"""
new = """        if self.len != dst.len() {
            return None;
        }
        let lo = dst.as_ptr() as usize;
        crate::dig_thp::ensure(lo, lo + dst.len());
        self.emit(scratch, dst, kernels)"""
assert old in s; s = s.replace(old, new, 1); p.write_text(s)
p = d / "examples/dig.rs"; s = p.read_text()
s = s.replace('println!("arm {arm}', 'eprintln!("thp populated/waits {:?}", mibz2::dig_thp_counts());\n        println!("arm {arm}', 1)
p.write_text(s)
