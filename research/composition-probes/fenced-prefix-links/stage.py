"""Reuse #3963's observer site and queue slices in a disposable export."""

import runpy
import sys
from pathlib import Path

here = Path(__file__).resolve().parent
stage = Path(sys.argv[1]).resolve()
assert stage.parent == here.parents[2] / "target"
assert (stage / "probe-export").is_file() and not (stage / ".git").exists()
runpy.run_path(str(here.parents[1] / "permutation-constructor-probes/radix-inline-wire/stage.py"))
unit = stage / "src/open/radix.rs"
unit.write_bytes((here / "observer.rs").read_bytes())
for name in sys.argv[2:]:
    assert name in {"book", "paid"}
    unit.with_name(name + ".rs").write_bytes((here / (name + ".rs")).read_bytes())
if "book" in sys.argv:
    unit.with_name("tables.txt").write_bytes((here / "tables.txt").read_bytes())
if "paid" in sys.argv:
    lib = stage / "src/lib.rs"
    lib.write_text("#![cfg_attr(vector, feature(portable_simd))]\n" + lib.read_text())
