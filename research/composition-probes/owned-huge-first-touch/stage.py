#!/usr/bin/env python3
"""stage.py OUT: the shipped v0.5.35-kernel decoder at PIN with the page-constructor arms.
Every patch must match exactly once."""
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
PIN = "da34a72553"
INPUTS = ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "README.md", "src", "examples", "tests", "benches"]


def once(path, old, new):
    text = path.read_text()
    if text.count(old) != 1:
        sys.exit(f"{path}: {text.count(old)} matches for {old[:80]!r}")
    path.write_text(text.replace(old, new))


out = Path(sys.argv[1])
out.mkdir(parents=True)
root = subprocess.check_output(["git", "-C", str(HERE), "rev-parse", "--show-toplevel"], text=True).strip()
tar = subprocess.run(["git", "archive", PIN, *INPUTS], cwd=root, check=True, stdout=subprocess.PIPE).stdout
subprocess.run(["tar", "x", "-C", out], input=tar, check=True)
src = out / "src"
(src / "extent.rs").write_text((HERE / "extent.rs").read_text())
(out / "examples" / "owned.rs").write_text((HERE / "owned.rs").read_text())
once(src / "lib.rs", "mod demand_zero;\n", """mod demand_zero;
#[doc(hidden)]
pub mod extent;
#[doc(hidden)]
pub fn direct_at(data: &[u8], workers: usize) -> Option<Vec<u8>> {
    placed::contiguous::budget::attempt_budget(data, workers, placed::contiguous::MAX_OUTPUT).map(|x| x.0)
}
""")
b = src / "placed" / "contiguous" / "budget.rs"
once(b, "    decode.decoders.resize_with(shape.workers",
     "    crate::extent::advise(&mut dst);\n    decode.decoders.resize_with(shape.workers")
once(src / "placed" / "contiguous.rs", "                    if buf.finish(dst, k)? != stored {",
     "                    crate::extent::own(dst);\n                    if buf.finish(dst, k)? != stored {")
c = src / "placed" / "contiguous.rs"
once(c, "            if st.pending[i].is_some() {\n", """            let planned = st.next == st.pending.len() || st.next - i >= self.window;
            crate::extent::guard(st.tail);
            if st.pending[i].is_some() && (planned || crate::extent::ready(st.tail)) {
""")
once(c, "                st.tail = tail;\n", "                st.tail = tail;\n                crate::extent::assign(dst);\n")
