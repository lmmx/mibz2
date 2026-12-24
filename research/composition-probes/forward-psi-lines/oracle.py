"""Measure old code in disposable release readers. No forward proposal is built here."""

from pathlib import Path
import subprocess as sp
import sys
import types

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASE = "10ffe9de12b672823eb9a4553def8b89d1656371"
OLD = "ba94ff5ceda1b68a66bb2978af9674604569847d:src/c30.rs"
PRICES = "4922afd2a377dd75f0f9e23cf0f1e92baa77802d:research/permutation-constructor-probes/lf16-boundary-carry/"


def pinned(path):
    """The fixed contents of a git object, read from the repo root."""
    return sp.check_output(["git", "show", path], cwd=ROOT).decode()


def source(name):
    """Use the earlier release driver verbatim unless the caller modifies an entry point."""
    module = types.ModuleType(name)
    module.__file__ = str(HERE / (name + ".py"))
    path = PRICES + name + ".py"
    exec(compile(pinned(path), path, "exec"), vars(module))
    return module


driver = source("build")
driver.BASE = BASE
stock = driver.edit
once = driver.once


def historical(dest, kind, mode):
    """The old consumer is the measured oracle. The original constructor is charged too."""
    stock(dest, "base", "clock")
    if kind == "base":
        return
    assert mode == "clock" and kind in {"historical", "census"}
    src = dest / "src"
    bwt = src / "bwt.rs"
    s = bwt.read_text()
    call = "                assert!(crate::runs::fill(r,n,&mut self.tt,k));"
    if kind == "census":
        s += (HERE / "count.rs").read_text()
        s = once(s, call, "                count(r.records(),n,orig_ptr);\n" + call)
        bwt.write_text(s)
        return
    # Only take the existing build_records and walk_records interface. The
    # removed unused fallback field would recursively contain Segmented.
    old = pinned(OLD)
    old = old[: old.index("impl<const S: bool> InverseBwt for Compact30Of")]
    old = once(old, "    fallback: Segmented,\n", "")
    old += """
impl Compact30 {
    pub(super) fn bytes(&self) -> usize {
        self.c.rec.capacity()*64 + self.c.raw.capacity()*128
    }
    pub(super) fn segments(&self) -> &SegScratch { &self.c.s }
}
"""
    (src / "bwt").mkdir(exist_ok=True)
    (src / "bwt/legacy.rs").write_text(old)
    s += "\nmod legacy;\n"
    s = once(
        s,
        "pub struct Segmented {",
        """pub struct Segmented {
    legacy: legacy::Compact30,
    column: Vec<u8>,""",
    )
    s = once(
        s,
        call,
        """                let ll=&mut self.column;
                ll.clear();
                ll.reserve(n);
                for &p in r.records() {
                    let len=(p & 255) as usize;
                    ll.resize(ll.len()+len,(p>>8) as u8);
                }
                assert_eq!(ll.len(),n);
                assert!(self.legacy.build_records(ll,_counts));""",
    )
    s = once(
        s,
        "walk_back_room_with_kernels(&mut self.tt,orig_ptr,out,&mut self.seg,k);",
        "self.legacy.walk_records(orig_ptr,out);",
    )
    s = once(s, "let z=&self.seg;", "let z=self.legacy.segments();")
    s = once(
        s,
        "4*self.tt.0.capacity(),0,out.capacity()",
        "4*self.tt.0.capacity(),self.legacy.bytes()+ll.capacity(),out.capacity()",
    )
    bwt.write_text(s)


def build(folder, kind):
    """Keep all compiled and generated files in the scratch directory."""
    driver.edit = historical
    driver.build(folder, kind + "-clock")


if __name__ == "__main__":
    build(Path(sys.argv[1]).resolve(), sys.argv[2])
