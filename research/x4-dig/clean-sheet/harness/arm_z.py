"""Arm Z (oracle): the destination is provisioned (allocated and every page written) before
the timed call; try_zeroed hands that vector over when its capacity matches. Research only:
prefaulting outside the call is never a speedup, it prices provisioning."""
import sys, pathlib
d = pathlib.Path(sys.argv[1])
p = d / "src/demand_zero.rs"; s = p.read_text()
s = s.replace("pub(crate) fn try_zeroed(n: usize) -> Option<Vec<u8>> {\n", """pub(crate) static DIG_PREPARED: std::sync::Mutex<Option<Vec<u8>>> = std::sync::Mutex::new(None);
pub(crate) static DIG_LAST_N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
pub(crate) fn try_zeroed(n: usize) -> Option<Vec<u8>> {
    DIG_LAST_N.store(n, std::sync::atomic::Ordering::Relaxed);
    if let Some(v) = DIG_PREPARED.lock().unwrap().take() {
        if v.len() == n && v.capacity() == n {
            return Some(v);
        }
    }
""", 1)
p.write_text(s)
p = d / "src/lib.rs"; s = p.read_text()
s += """
/// x4-dig oracle Z: provision the next destination outside the timed call.
#[doc(hidden)]
pub fn dig_prepare() {
    let n = demand_zero::DIG_LAST_N.load(std::sync::atomic::Ordering::Relaxed);
    let mut v = demand_zero::try_zeroed(n).unwrap();
    for i in (0..n).step_by(4096) { v[i] = 0; }
    std::hint::black_box(&mut v);
    *demand_zero::DIG_PREPARED.lock().unwrap() = Some(v);
}
"""
p.write_text(s)
p = d / "examples/dig.rs"; s = p.read_text()
s = s.replace("        let r0 = ru();\n", "        mibz2::dig_prepare();\n        let r0 = ru();\n", 1)
p.write_text(s)
