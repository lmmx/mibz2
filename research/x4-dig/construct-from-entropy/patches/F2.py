# F without the symbol-level admission pass (which FT measured at 404 ms): admission after
# the fold as `Kernel::fold` does it (unforced literal gate `fold::refused`, then `cap` on the
# fold's own record and row counts). The fold mechanism itself, paid, on the direct route.
import sys, pathlib
sys.path.insert(0, str(pathlib.Path(__file__).parent))
from _util import rep
import F
def apply(d):
    F.apply(d)
    o = pathlib.Path(d) / "src/open.rs"
    rep(o, "        let (recs0, n0) = Self::admit_from_syms(b)?;\n        if n0 < 65_536 || p as usize >= n0 || n0 > bound {\n            return None;\n        }\n        let cap = Self::cap(recs0, n0, p)?;\n", "")
    rep(o, "fold::front_compact(b, scratch_runs, k, &mut sink, usize::MAX)", "fold::front_compact(b, scratch_runs, k, &mut sink, fold::refused(bound))")
    rep(o, "        if n != n0 || records != recs0 || p as usize >= n || over || ns > strips {\n            return None;\n        }\n",
           "        if n < 65_536 || p as usize >= n || over || ns > strips {\n            return None;\n        }\n        let cap = Self::cap(records, n, p)?;\n")
