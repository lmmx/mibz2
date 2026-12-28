#!/usr/bin/env python3
"""usage: marks.py TREE SHIPPED_MAKE: marks at the stage boundaries of a tree of `../make.py`, for the tracer, and `examples/cfe.rs`.

They are those of the marked copies that the shipped decoder and the four changes were priced in (`../ordinary/decoder/make.py`), at the same
places: 1 header and tables, 6 lookups, 2 front, 8 the question to the open kernel, 9 fill, 10 walk, 3 the rest of the plan, 4 finish; and
11 the zeros that the front's `State` begins with. The blocks before the last carry 100 more. SHIPPED_MAKE is `shipped/make.py`, whose edits are made to TREE as it stands."""
import pathlib
import sys

out = pathlib.Path(sys.argv[1]).resolve()
said = pathlib.Path(sys.argv[2]).read_text()
start = 'p = out / "src/placed/contiguous.rs"\n'
assert said.count(start) == 1
said = said[said.index(start):]
# the same places in this tree, where a worker's inversion is a function of its own and asks the pool for its buffers
for old, new in (("                        let program = buf.", "                    let program = buf."),
                 ("\\n                        if let Some(len) = s.inverse.try_program_ranks(", "\\n                    if let Some(len) = s.inverse.try_program_ranks("),
                 ('s.index("            let n = runs::front_compact(")', 's.index("        let n = runs::front_compact_or_none(")'),
                 ('s.index("            if ptr as usize >= n {", i)', 's.index("        if ptr as usize >= n {", i)'),
                 ("    let mut d = Decoder::default();\n", "    let pool = Pool::new(State::fresh(0), 1);\n    let mut d = Decoder::default();\n"),
                 ("d.plan(data, ", "d.plan(&pool, 0, data, ")):
    assert old in said, old
    said = said.replace(old, new)
exec(compile(said, sys.argv[2], "exec"))


def edit(name, *changes):
    p = out / "src" / name
    t = p.read_text()
    for old, new in changes:
        assert t.count(old) == 1, (name, t.count(old), old)
        t = t.replace(old, new)
    p.write_text(t)


ask = "        let mut asked = OpenCells::ask(&s.runs, n, ptr, k);\n"
edit("placed/contiguous.rs", (ask, "        crate::cfe::mark(8);\n" + ask + "        crate::cfe::mark(3);\n"))
room = "    let (syms, st) = state_behind(&mut b.syms.bytes).ok_or(Undecided)?;\n"
edit("runs/windows.rs", (room, "    crate::cfe::mark(11);\n" + room + "    crate::cfe::mark(2);\n"))
edit("bwt.rs", ('''        if !crate::runs::fill(r, n, &mut self.tt, k) {
            return false;
        }
        walk_back_room_with_kernels(&mut self.tt, orig_ptr, out, &mut self.seg, k);
        self.seg.give_back();
        true
''', '''        crate::cfe::mark(9);
        if !crate::runs::fill(r, n, &mut self.tt, k) {
            return false;
        }
        crate::cfe::mark(10);
        walk_back_room_with_kernels(&mut self.tt, orig_ptr, out, &mut self.seg, k);
        self.seg.give_back();
        crate::cfe::mark(3);
        true
'''))
# CFE_SKIP=ID,ID,..: marks whose code the tracer leaves out, to stay within its 60 million instructions
edit("lib.rs",
     ("            PAD[if id == 0 { 0 } else { (id + plus) as usize & 255 }].store(1, Relaxed);\n",
      """            let at = if id == 0 { 0 } else { (id + plus) as usize & 255 };
            PAD[if SKIP[at].load(Relaxed) != 0 { 0 } else { at }].store(1, Relaxed);
"""),
     ("    static PLUS: AtomicU32", "    static SKIP: [AtomicU8; 256] = [const { AtomicU8::new(0) }; 256];\n    static PLUS: AtomicU32"),
     ("        if PLUS.swap(plus, Relaxed) == u32::MAX {\n",
      """        if PLUS.swap(plus, Relaxed) == u32::MAX {
            for x in std::env::var("CFE_SKIP").unwrap_or_default().split(',').filter_map(|x| x.parse::<usize>().ok()) {
                SKIP[x].store(1, Relaxed);
            }
"""))
