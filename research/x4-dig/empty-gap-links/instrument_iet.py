"""instrument_iet.py DIR: on top of instrument.py, split induce into build/elim/seal (dig slots
10/11/spare via a second static) and count elimination steps by class (gap-gap, gap-strip,
strip-gap, strip-strip) and nodes by kind. Research only; no decoder logic changes."""
import sys
from pathlib import Path
d = Path(sys.argv[1])
def sub(path, old, new, count=1):
    p = d / path; s = p.read_text()
    assert s.count(old) == count, (path, old[:70], s.count(old))
    p.write_text(s.replace(old, new))
p = d / "src/lib.rs"; s = p.read_text()
s = s.replace('pub const NAMES: [&str; 12] = ["item", "front", "pass1", "fixup", "induce", "wire",\n        "edited", "chase", "emit", "try_program", "plan_other", "spare"];',
 'pub const NAMES: [&str; 12] = ["item", "front", "pass1", "fixup", "induce", "wire",\n        "edited", "chase", "emit", "try_program", "build", "elim"];\n    pub static N: [AtomicU64; 8] = [const { AtomicU64::new(0) }; 8];\n    pub const NN: [&str; 8] = ["gg", "gs", "sg", "ss", "gapnodes", "stripnodes", "bands", "litbands"];')
p.write_text(s)
f = "src/open/endpoint/out_scratch_flat.rs"
sub(f, "        let mut e = FlatSliceElim::<L> {\n            a: arena,\n            tape,\n            nodes: 0,\n            _links: std::marker::PhantomData,\n        };\n        e.node(0, 0);",
       "        let __t = crate::dig::start(10);\n        let mut e = FlatSliceElim::<L> {\n            a: arena,\n            tape,\n            nodes: 0,\n            _links: std::marker::PhantomData,\n        };\n        e.node(0, 0);")
sub(f, "        let (mut remaining, mut steps) = (n, 0);\n        let spirals = widest > CERTIFIED_WIDTH;\n        stats.spirals = spirals;\n        if spirals {",
       "        __t.stop();\n        crate::dig::N[4].fetch_add((e.nodes as usize - 1 - ns) as u64, std::sync::atomic::Ordering::Relaxed);\n        crate::dig::N[5].fetch_add(ns as u64, std::sync::atomic::Ordering::Relaxed);\n        let __t = crate::dig::start(11);\n        let (mut remaining, mut steps) = (n, 0);\n        let spirals = widest > CERTIFIED_WIDTH;\n        stats.spirals = spirals;\n        if spirals {")
sub(f, "        stats.steps = steps;\n        if e.tape.failed {\n            return None;\n        }",
       "        __t.stop();\n        stats.steps = steps;\n        if e.tape.failed {\n            return None;\n        }")
# step class counts (counted in a separate static, only in COUNT builds)
sub(f, "            let word = self.tape.put(self.word(x), self.word(y));\n            if aw <= bw {",
       "            if cfg!(dig_count) { let c = (if self.word(x) == 0 { 0 } else { 2 }) + (if self.word(y) == 0 { 0 } else { 1 }); crate::dig::N[c].fetch_add(1, std::sync::atomic::Ordering::Relaxed); }\n            let word = self.tape.put(self.word(x), self.word(y));\n            if aw <= bw {")
sub(f, "                bands.push(Band::new(k + width, dst, code));\n                in_node += width;\n                k += width;\n                if in_node == node_width {\n                    id = L::next(live, id, 0);",
       "                if cfg!(dig_count) { crate::dig::N[6].fetch_add(1, std::sync::atomic::Ordering::Relaxed); if wlen == 0 { crate::dig::N[7].fetch_add(1, std::sync::atomic::Ordering::Relaxed); } }\n                bands.push(Band::new(k + width, dst, code));\n                in_node += width;\n                k += width;\n                if in_node == node_width {\n                    id = L::next(live, id, 0);")
sub("examples/x4dig.rs", 'eprintln!("DIG {}", v.iter()', 'eprintln!("CNT {}", mibz2::dig::NN.iter().zip(mibz2::dig::N.iter()).map(|(n, c)| format!("{n}={}", c.swap(0, std::sync::atomic::Ordering::Relaxed))).collect::<Vec<_>>().join(" ")); eprintln!("DIG {}", v.iter()')
print("iet-instrumented", d)
