"""turned.py TO: a copy of the tree in TO with the reviewers' turnstile at the places where their copy of the shipped decoder has it"""
import pathlib, shutil, sys
me = pathlib.Path("/home/user/mibz2/target/cfe-text"); to = pathlib.Path(sys.argv[1]); tree = pathlib.Path(sys.argv[2]) if len(sys.argv) > 2 else me / "tree"
shutil.rmtree(to, ignore_errors=True)
shutil.copytree(tree, to, ignore=lambda d, n: [x for x in n if x == "target" or x == ".git"])
s = me / "b-memory/t-stock/src"
for f in ("placed.rs", "placed/contiguous/budget.rs"): shutil.copy(s / f, to / "src" / f)
c = to / "Cargo.toml"; c.write_text(c.read_text().replace('version = "0.5.38"', 'version = "0.5.39"', 1).replace('crate-type = ["cdylib", "rlib"]', 'crate-type = ["lib"]'))
a = (s / "placed/contiguous.rs").read_text()
mod = a[a.index("/// (measurement) One worker at a time"):a.index("#[derive(Default)]\nstruct Buffer {")]
p = to / "src/placed/contiguous.rs"; t = p.read_text()
def put(a, b):
    global t
    assert t.count(a) == 1, (a, t.count(a)); t = t.replace(a, b)
put("            st = self.moved.wait(st).unwrap();\n", "            if turn::ON.load(std::sync::atomic::Ordering::Relaxed) {\n                drop(st);\n                turn::step(true);\n                st = self.state.lock().unwrap();\n                continue;\n            }\n            st = self.moved.wait(st).unwrap();\n")
put("        while let Some(job) = self.take() {\n", "        while let Some(job) = {\n            turn::step(false);\n            turn::job(0);\n            self.take()\n        } {\n")
put("        let mut kept = pool.kept(me)?;\n", "        turn::step(false);\n        let mut kept = pool.kept(me)?;\n")
put("        let n = runs::front_compact_or_none(b, &mut s.runs, k)?;\n", "        let n = runs::front_compact_or_none(b, &mut s.runs, k);\n        turn::step(false);\n        let n = n?;\n")
put("        if !asked.perhaps() {\n", "        turn::step(false);\n        if !asked.perhaps() {\n")
put("levels[i], &mut buf, k)?;\n", "levels[i], &mut buf, k);\n                    turn::step(false);\n                    let plan = plan?;\n")
put("                    let plan = decoder.plan(self", "                    turn::job(1 + 2 * i);\n                    let plan = decoder.plan(self")
put("                    if buf.finish(dst, k)? != stored {", "                    turn::job(2 + 2 * (dst.len() % 1_000_003));\n                    turn::step(false);\n                    let sum = buf.finish(dst, k);\n                    turn::step(false);\n                    if sum? != stored {")
put("        let run = |me: usize, decoder: &mut Decoder| {\n", "        turn::begin(self.decoders.len());\n        let run = |me: usize, decoder: &mut Decoder| {\n            turn::enter(me);\n")
put("                pool.cancel();\n            }\n        };\n", "                pool.cancel();\n            }\n            turn::leave();\n        };\n")
put("#[derive(Default)]\nstruct Buffer {", mod + "#[derive(Default)]\nstruct Buffer {")
put("pub use budget::decode_direct_within;", "pub use budget::{decode_direct_within, REFUSED};")
p.write_text(t)
