"""A private copy of the decoder whose front is `dense`: the shipped constructor reads what that kernel wrote.

usage: python3 wire.py [TO]    from anywhere; TO is target/cfe-kern-wired by default

Reads target/cfe-shipped/head (`shipped/make.py`), which it leaves alone. In the copy `runs::ranks::try_front` asks the
dense front first and goes on as shipped if that declines; with SHIPPED_FRONT set it does not ask. The example `cfe`
decodes blocks, checks each CRC and says how many blocks the dense front took.
"""
import pathlib
import re
import shutil
import sys

here = pathlib.Path(__file__).resolve().parent
root = here.parents[3]
head = root / "target/cfe-shipped/head"
to = pathlib.Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else root / "target/cfe-kern-wired"
shutil.copytree(head, to, dirs_exist_ok=True)


def edit(path, *changes):
    s = (head / path).read_text()
    for a, b in changes:
        assert s.count(a) >= 1, (path, a)
        s = s.replace(a, b, 1)
    (to / path).write_text(s)


s = (here / "src/dense.rs").read_text()
s = re.sub(r"^//!.*\n", "", s, flags=re.M)
s = s.replace("use crate::Front;\nuse mibz2::cfe::{Canon, Syms};\n", "use crate::block::CompactSymbols;\n")
# (the reader for the checks stays behind)
a = s.index("impl Front for Dense {")
s = s[:a] + s[s.index("/// Where the shipped front asks for too many", a):]
s = s.replace("attempt(&mut self, s: &Syms)", "attempt(&mut self, s: &CompactSymbols)")
for x, y in [
    ("s.bytes()", "&s.syms.bytes[..]"),
    ("s.max_len()", "s.max_len"),
    ("s.seq()", "&s.seq_to_unseq"),
    ("s.alphabet()", "usize::from(s.eob)"),
    ("s.orig_ptr()", "s.orig_ptr"),
]:
    s = s.replace(x, y)
# (the stand-ins for the assembly are Miri's alone there)
s = s.replace('any(miri, feature = "portable")', "miri")
s = s.replace('    #[cfg(feature = "parts")]\n    mibz2::cfe::mark(_id);\n', "")
s += '''
pub(crate) static TAKEN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// The block by this front, left in `r` and `out` as the shipped one leaves it
pub(crate) fn wired(b: &CompactSymbols, r: &mut super::ranks::Ranks, out: &mut Vec<u8>, short: bool) -> Option<usize> {
    let mut d = std::mem::take(&mut r.dense)?;
    d.short = short;
    std::mem::swap(&mut d.out, out);
    // SAFETY: `admits` has asked for AVX2, BMI2, LZCNT and POPCNT
    let ok = unsafe { d.attempt(b) };
    std::mem::swap(&mut d.out, out);
    if ok.is_some() {
        TAKEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let in_out = (out.len() / (2 * STRIDE as usize)) as u32;
        let (next, cuts) = r.queues.begin(in_out as usize, d.cuts.len());
        // SAFETY: `begin` made room for both
        unsafe {
            std::ptr::copy_nonoverlapping(d.st.next.as_ptr(), next, d.st.chunks as usize);
            std::ptr::copy_nonoverlapping(d.cuts.as_ptr().cast(), cuts, 256 * d.cuts.len());
        }
        r.queues.finish(d.st.heads, in_out, d.st.chunks, d.cuts.len());
        std::mem::swap(&mut r.strips, &mut d.strips);
        (r.rows.0, r.thin.0, r.thick.0) = (d.rows, d.thin, d.thick);
        (r.m, r.n, r.mark, r.runs) = (d.m, d.n, d.mark, d.runs);
    }
    r.dense = Some(d);
    ok.map(|()| r.n)
}
'''
(to / "src/runs/dense.rs").write_text(s)
edit("src/runs.rs", ("pub(crate) mod ranks;", "pub(crate) mod dense;\npub(crate) mod ranks;"))
edit(
    "src/runs/ranks.rs",
    ("    pub(crate) runs: usize,\n}\n", "    pub(crate) runs: usize,\n    pub(crate) dense: Option<Box<super::dense::Dense>>,\n}\n"),
    (
        "    // SAFETY: the CPU has every feature this enables\n    let records =",
        '''    if std::env::var_os("SHIPPED_FRONT").is_none() {
        r.dense.get_or_insert_with(Default::default);
        if let Some(n) = super::dense::wired(b, r, out, short) {
            return Some(n);
        }
    }
    // SAFETY: the CPU has every feature this enables
    let records =''',
    ),
)
edit(
    "src/lib.rs",
    (
        "pub mod cfe {\n",
        "pub mod cfe {\n    pub fn taken() -> usize {\n        crate::runs::dense::TAKEN.load(Relaxed)\n    }\n",
    ),
)
edit("examples/cfe.rs", ('println!("{n} bytes");', 'println!("{n} bytes, {} blocks by the dense front", mibz2::cfe::taken());'))
print(to)
