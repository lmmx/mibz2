# Instrumented arm: thread-CPU timers around existing calls only.
import sys, pathlib
sys.path.insert(0, str(pathlib.Path(__file__).parent))
from _util import rep, TIMERS
def apply(d):
    d = pathlib.Path(d)
    (d / "src/lib.rs").write_text((d / "src/lib.rs").read_text() + TIMERS)
    c = d / "src/placed/contiguous.rs"
    rep(c, "        let mut br = Bits::at(item_window(data, bit), bit);\n",
           "        let tp = crate::dig_now();\n        let mut br = Bits::at(item_window(data, bit), bit);\n")
    rep(c, "        if br.overran() {\n            return None;\n        }\n        let s = &mut self.scratch;",
           "        crate::dig_add(0, tp);\n        if br.overran() {\n            return None;\n        }\n        let s = &mut self.scratch;")
    rep(c, "            let n = runs::front_compact(&b, &mut s.runs, k).ok()?;\n",
           "            let t1 = crate::dig_now();\n            let n = runs::front_compact(&b, &mut s.runs, k).ok()?;\n            crate::dig_add(1, t1);\n")
    rep(c, "                return prog.finish(&self.pre, dst, k);",
           "                let t8 = crate::dig_now();\n                let r = prog.finish(&self.pre, dst, k);\n                crate::dig_add(8, t8);\n                return r;")
    o = d / "src/open.rs"
    rep(o, "            self.construct_first_slot8(records, p, cap, &mut out[..], avx2)\n",
           "            { let t2 = crate::dig_now(); let r = self.construct_first_slot8(records, p, cap, &mut out[..], avx2); crate::dig_add(2, t2); r }\n")
    rep(o, "        let mut cursors = if INDUCE {\n", "        let t3 = crate::dig_now();\n        let mut cursors = if INDUCE {\n")
    rep(o, "        stats.bands = self.bands.len();\n", "        crate::dig_add(3, t3);\n        let t4 = crate::dig_now();\n        stats.bands = self.bands.len();\n")
    rep(o, "        (stats, mark, bits)\n    }\n\n    #[cfg(test)]\n    pub fn run<",
           "        crate::dig_add(4, t4);\n        (stats, mark, bits)\n    }\n\n    #[cfg(test)]\n    pub fn run<")
    rep(o, "        plan.capture(&mut self.open, n, stats.retained, root, bits, scratch)\n",
           "        let t5 = crate::dig_now();\n        let r = plan.capture(&mut self.open, n, stats.retained, root, bits, scratch);\n        crate::dig_add(5, t5);\n        r\n")
    # pre-finish part of finish_with (strip fixup/image order) = slot 9
    rep(o, "        let First {\n            thick_rows,\n            thin,\n            thick,\n            m,\n            mark,\n            mark_byte,\n            runs,\n        } = *f;\n",
           "        let t9 = crate::dig_now();\n        let First {\n            thick_rows,\n            thin,\n            thick,\n            m,\n            mark,\n            mark_byte,\n            runs,\n        } = *f;\n")
    rep(o, "        let t3 = crate::dig_now();\n", "        crate::dig_add(9, t9);\n        let t3 = crate::dig_now();\n")
    p = d / "src/open/out_tail_tour/program.rs"
    rep(p, "        let Some(end) = interval_rle::edited_length(o, n, m, root, bits) else {",
           "        let t6 = crate::dig_now();\n        let el = interval_rle::edited_length(o, n, m, root, bits);\n        crate::dig_add(6, t6);\n        let Some(end) = el else {")
    rep(p, "        self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)?;",
           "        let t7 = crate::dig_now();\n        let rr = self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch);\n        crate::dig_add(7, t7);\n        rr?;")
    # driver prints the stage split
    dr = d / "examples/dig.rs"
    rep(dr, "                drop(out);\n                println!(\"{{\\\"rep\\\"",
            "                drop(out);\n                eprintln!(\"stages_ns {:?}\", mibz2::dig_take());\n                println!(\"{{\\\"rep\\\"")
