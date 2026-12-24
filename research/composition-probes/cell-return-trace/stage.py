"""Hook only the ordinary sorted-header call of a disposable export."""

import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
dest = Path(sys.argv[1]).resolve()
assert dest.parent == ROOT / "target" and not (dest / ".git").exists()
assert (dest / "probe-export").is_file()
src = dest / "src"
point = src / "open.rs"
s = point.read_text()
key = "return self.induced_out_scratch_flat(ns, n, thin, stats, tail);"
assert s.count(key) == 1
s = s.replace(key, "return drive::pair(self, ns, n, thin, stats, tail);")
point.write_text(s + "\npub(crate) mod drive;\n")
src.joinpath("open/drive.rs").write_bytes((HERE / "drive.rs").read_bytes())
units = src / "open/drive"
units.mkdir()
for f in ["cells.rs", "inline.rs", "lanes.rs", "verify.rs"]:
    (units / f).write_bytes((HERE / f).read_bytes())
with (src / "lib.rs").open("a") as f:
    print("\npub use open::drive::run as cell_trial;", file=f)
