"""Stage timers (thread CPU, research_probe slots) for a staged v0.5.33 tree:
t0 Huffman read, t1 MTF/RLE2 front, t2 Open construction, t3 program capture,
t4 program finish (spell + tile CRC), t5 destination allocation."""
import sys
from pathlib import Path
T = "crate::research_probe::thread_ns()"
def A(i, v): return f"crate::research_probe::add({i}, {T} - {v});"
P = [
 ("src/placed/contiguous.rs", "        let mut br = Bits::at(item_window(data, bit), bit);\n",
  f"        let mut br = Bits::at(item_window(data, bit), bit);\n        let __t0 = {T};\n"),
 ("src/placed/contiguous.rs", "        if br.overran() {\n            return None;\n        }\n        let s = &mut self.scratch;",
  f"        {A(0,'__t0')}\n        if br.overran() {{\n            return None;\n        }}\n        let s = &mut self.scratch;"),
 ("src/placed/contiguous.rs", "            let n = runs::front_compact(&b, &mut s.runs, k).ok()?;",
  f"            let __t1 = {T};\n            let n = runs::front_compact(&b, &mut s.runs, k).ok()?;\n            {A(1,'__t1')}"),
 ("src/open.rs", "        self.open.rle_meta.enabled = true;\n        let built",
  f"        self.open.rle_meta.enabled = true;\n        let __t2 = {T};\n        let built"),
 ("src/open.rs", "        let (stats, root, bits) = built?;\n        plan.capture(&mut self.open, n, stats.retained, root, bits, scratch)\n",
  f"        {A(2,'__t2')}\n        let (stats, root, bits) = built?;\n        let __t3 = {T};\n        let __r = plan.capture(&mut self.open, n, stats.retained, root, bits, scratch);\n        {A(3,'__t3')}\n        __r\n"),
 ("src/placed/contiguous.rs", "                return prog.finish(&self.pre, dst, k);",
  f"                let __t4 = {T};\n                let __r = prog.finish(&self.pre, dst, k);\n                {A(4,'__t4')}\n                return __r;"),
 ("src/placed/contiguous/budget.rs", "    let mut dst = crate::demand_zero::try_zeroed(shape.capacity)?;",
  f"    let __t5 = {T};\n    let mut dst = crate::demand_zero::try_zeroed(shape.capacity)?;\n    {A(5,'__t5')}"),
]
root = Path(sys.argv[1])
for rel, old, new in P:
    p = root / rel; t = p.read_text()
    assert t.count(old) == 1, (rel, old[:50])
    p.write_text(t.replace(old, new, 1))
