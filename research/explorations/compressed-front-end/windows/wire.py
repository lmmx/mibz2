"""A private copy of the decoder whose records front is `front.rs`: every stage after it reads what this kernel wrote.

usage: python3 wire.py [TO [FROM]]    from anywhere; TO is target/cfe-windows/wired by default. FROM: another copy to put the kernel into, for
one that has more changes in it: target/cfe-ordinary/changed, for every change to text and binaries in one decoder (`../ordinary/decoder/four.sh`)

Reads target/cfe-windows/head (`make.py`), which it leaves alone. In the copy `runs::front_compact` asks the kernel first and goes on as
shipped where that declines; with SHIPPED_FRONT set it does not ask. The example `cfe` decodes blocks, checks each CRC and says how many
blocks the kernel took. The copy's own unit tests run with the kernel in place.
"""
import pathlib
import re
import shutil
import sys

here = pathlib.Path(__file__).resolve().parent
root = here.parents[3]
head = pathlib.Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else root / "target/cfe-windows/head"
to = pathlib.Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else root / "target/cfe-windows/wired"
shutil.copytree(head, to, dirs_exist_ok=True)


def edit(path, *changes):
    s = (head / path).read_text()
    for a, b in changes:
        assert s.count(a) >= 1, (path, a)
        s = s.replace(a, b, 1)
    (to / path).write_text(s)


s = (here / "src/front.rs").read_text()
s = re.sub(r"^//!.*\n", "", s, flags=re.M)
s = s.replace('    #[cfg(feature = "parts")]\n    mibz2::cfe::mark(_id);\n', "")
s = s.replace('if cfg!(feature = "plain")', "if false")
s = s.replace('if cfg!(feature = "guards") { 4096 } else { 0 }', "0").replace('        #[cfg(not(feature = "guards"))]\n', "")
s = re.sub(r'        #\[cfg\(feature = "guards"\)\]\n.*\n', "", s)
s = re.sub(r'#\[cfg\(feature = "guards"\)\]\nimpl Front \{\n.*?\n\}\n\n', "", s, flags=re.S)
assert "guards" not in re.sub(r"//.*", "", s), "what the tests' build adds is still there"
s = "#![allow(missing_docs)]\n" + s + '''
pub(crate) static TAKEN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
'''
(to / "src/runs/windows.rs").write_text(s)
edit(
    "src/runs.rs",
    ("pub(crate) mod ranks;", "pub(crate) mod ranks;\n#[cfg(target_arch = \"x86_64\")]\npub(crate) mod windows;"),
    ("    lit: Vec<u64>,\n", "    windows: Option<Box<windows::Front>>,\n    lit: Vec<u64>,\n"),
    ("            lit: Vec::new(),\n", "            windows: None,\n            lit: Vec::new(),\n"),
    (
        "    if front_fast(k) {\n        // SAFETY: `front_fast` holds only when AVX2, BMI1, BMI2, LZCNT and POPCNT were\n        // detected. `pos256`",
        '''    if front_fast(k) && std::env::var_os("SHIPPED_FRONT").is_none() {
        let mut f = r.windows.take().unwrap_or_default();
        let s = windows::Block { syms: bytes, pos256, seq: &b.seq_to_unseq, eob: b.eob, max_len: b.max_len };
        std::mem::swap(&mut f.runs, &mut r.runs);
        let n = f.front(&s);
        std::mem::swap(&mut f.runs, &mut r.runs);
        let counts = f.counts;
        r.windows = Some(f);
        if let Some(n) = n {
            windows::TAKEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            r.counts = counts;
            #[cfg(any(test, feature = "ideal-mtf"))]
            {
                r.per = [0; 256];
                r.runs.iter().for_each(|x| r.per[usize::from(x >> 8)] += 1);
            }
            // (one test asks by the bitmaps, which this front has not, whether a fast front took the block)
            #[cfg(test)]
            {
                r.lit.clear();
                r.lit.push(0);
            }
            (r.trusted, r.len) = (n < 1 << 24, n);
            r.injective = seq_is_injective(&b.seq_to_unseq, b.eob);
            return Ok(n);
        }
    }
    #[cfg(target_arch = "x86_64")]
    if front_fast(k) {
        // SAFETY: `front_fast` holds only when AVX2, BMI1, BMI2, LZCNT and POPCNT were
        // detected. `pos256`''',
    ),
)
edit(
    "src/lib.rs",
    ("pub mod cfe {\n", "pub mod cfe {\n    pub fn taken() -> usize {\n        crate::runs::windows::TAKEN.load(Relaxed)\n    }\n"),
)
edit("examples/cfe.rs", ('println!("{n} bytes");', 'println!("{n} bytes, {} blocks by the windows front", mibz2::cfe::taken());'))
print(to)
