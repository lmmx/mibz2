"""Addendum overlay (PROTOCOL.md addendum A): split each plan into Huffman read,
MTF/RLE2 front and the remainder (inversion, RLE1 plan or Qbase program).
Apply after overlay.py.  python3 overlay_plan.py TREE"""
import sys
from pathlib import Path
from overlay import edit

tree = Path(sys.argv[1])
c = tree / "src/placed/contiguous.rs"
t = c.read_text()
t = edit(t, "        let mut br = Bits::at(item_window(data, bit), bit);\n",
         "        let tp = budget::ledger::now();\n        let mut br = Bits::at(item_window(data, bit), bit);\n")
t = edit(t, "        if br.overran() {\n            return None;\n        }\n        let s = &mut self.scratch;",
         "        if br.overran() {\n            return None;\n        }\n        let th = budget::ledger::now();\n"
         "        self.events.push((3, 0, tp, th));\n        let s = &mut self.scratch;")
t = edit(t, "            let n = runs::front_compact(&b, &mut s.runs, k).ok()?;\n",
         "            let n = runs::front_compact(&b, &mut s.runs, k).ok()?;\n"
         "            self.events.push((4, 0, th, budget::ledger::now()));\n")
t = edit(t, "            let n = mtf::mtf_compact(&b, &mut s.ll, &mut s.counts, k).ok()?;\n",
         "            let n = mtf::mtf_compact(&b, &mut s.ll, &mut s.counts, k).ok()?;\n"
         "            self.events.push((5, 0, th, budget::ledger::now()));\n")
c.write_text(t)
