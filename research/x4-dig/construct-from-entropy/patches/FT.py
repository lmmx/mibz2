# F with T2's timers (diagnostic only): huff, the fold+finish+capture inside slot 3/4/5,
# plus a timer around try_program_folded (slot 1 reused: front fold + first pass + finish +
# capture) and a count of folded programs (slot 13 reused as 0 when every block folds).
import sys, pathlib
sys.path.insert(0, str(pathlib.Path(__file__).parent))
from _util import rep
import T2, F
def apply(d):
    T2.apply(d)
    F.apply(d)
    c = pathlib.Path(d) / "src/placed/contiguous.rs"
    rep(c, "                if let Some(len) = s\n                    .inverse\n                    .try_program_folded(&mut b, &mut s.runs, &mut s.rle, &mut buf.pre, program, k)\n                {\n",
           "                let tf = crate::dig_now();\n                let got = s\n                    .inverse\n                    .try_program_folded(&mut b, &mut s.runs, &mut s.rle, &mut buf.pre, program, k);\n                crate::dig_add(1, tf);\n                if let Some(len) = got {\n                    crate::DIG[12].fetch_add(1_000_000_000_000, std::sync::atomic::Ordering::Relaxed);\n")

_apply0 = apply
def apply(d):
    _apply0(d)
    o = pathlib.Path(d) / "src/open.rs"
    rep(o, "        let (recs0, n0) = Self::admit_from_syms(b)?;\n",
           "        let t10 = crate::dig_now();\n        let ad = Self::admit_from_syms(b);\n        crate::dig_add(10, t10);\n        let (recs0, n0) = ad?;\n")
    rep(o, "        let (n, records) = match fold::front_compact(b, scratch_runs, k, &mut sink, usize::MAX) {\n",
           "        let t11 = crate::dig_now();\n        let fr = fold::front_compact(b, scratch_runs, k, &mut sink, usize::MAX);\n        sink.flush();\n        crate::dig_add(11, t11);\n        let (n, records) = match fr {\n")
    rep(o, "            Err(_) => return None,\n        };\n        sink.flush();\n        let pass = sink.pass;", "            Err(_) => return None,\n        };\n        let pass = sink.pass;")
