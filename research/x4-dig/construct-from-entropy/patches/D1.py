# Oracle O1 (cost of the first pass in situ): run construct_first_slot8 twice per block.
# The call is idempotent (index-addressed writes, OutQMeta::new resets the spill), so the
# output is unchanged and core(D1) - core(Q) is the first pass's marginal in-situ cost:
# the most any mechanism that makes the first pass free could remove.
import sys, pathlib
sys.path.insert(0, str(pathlib.Path(__file__).parent))
from _util import rep
def apply(d):
    o = pathlib.Path(d) / "src/open.rs"
    rep(o, "            self.construct_first_slot8(records, p, cap, &mut out[..], avx2)\n",
           "            { let _ = std::hint::black_box(self.construct_first_slot8(records, p, cap, &mut out[..], avx2)); self.construct_first_slot8(records, p, cap, &mut out[..], avx2) }\n")
