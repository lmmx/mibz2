# T plus unit counters (12 syms, 13 records, 14 retained rows, 15 strips) and timers for the
# record passes the front could answer: records_injective (10) and admission (11).
import sys, pathlib
sys.path.insert(0, str(pathlib.Path(__file__).parent))
from _util import rep
import T
def apply(d):
    T.apply(d)
    d = pathlib.Path(d)
    o = d / "src/open.rs"
    rep(o, "        let recs = runs.records();\n        let cap = Self::cap(recs.len(), n, p)?;\n",
           "        let recs = runs.records();\n        crate::DIG[13].fetch_add(recs.len() as u64, std::sync::atomic::Ordering::Relaxed);\n        let t11 = crate::dig_now();\n        let cap = Self::cap(recs.len(), n, p)?;\n")
    rep(o, "        // The page tape goes to `scratch`; construction uses `work`.\n",
           "        crate::dig_add(11, t11);\n        // The page tape goes to `scratch`; construction uses `work`.\n        let t10 = crate::dig_now();\n        let inj = records_injective(recs);\n        crate::dig_add(10, t10);\n")
    rep(o, "            recs,\n            records_injective(recs),\n", "            recs,\n            inj,\n")
    rep(o, "        let (stats, root, bits) = built?;\n",
           "        let (stats, root, bits) = built?;\n        crate::DIG[14].fetch_add(stats.retained as u64, std::sync::atomic::Ordering::Relaxed);\n        crate::DIG[15].fetch_add(stats.thick as u64, std::sync::atomic::Ordering::Relaxed);\n")
    c = d / "src/placed/contiguous.rs"
    rep(c, "        crate::dig_add(0, tp);\n", "        crate::dig_add(0, tp);\n        crate::DIG[12].fetch_add(b.syms.byte_len() as u64, std::sync::atomic::Ordering::Relaxed);\n")
