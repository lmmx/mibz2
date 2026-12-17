# Oracle (cost of the MTF/RLE2 front in situ): run front_compact twice per block.
import sys, pathlib
sys.path.insert(0, str(pathlib.Path(__file__).parent))
from _util import rep
def apply(d):
    c = pathlib.Path(d) / "src/placed/contiguous.rs"
    rep(c, "            let n = runs::front_compact(&b, &mut s.runs, k).ok()?;\n",
           "            let _ = std::hint::black_box(runs::front_compact(&b, &mut s.runs, k).ok()?);\n            let n = runs::front_compact(&b, &mut s.runs, k).ok()?;\n")
